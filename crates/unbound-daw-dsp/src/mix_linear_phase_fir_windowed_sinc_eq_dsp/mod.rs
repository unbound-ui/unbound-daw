#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_TAPS: usize = 513;
const MIN_TAPS: usize = 5;
const DEFAULT_TAPS: usize = 129;
const MAX_BANDS: usize = 8;
const MAX_CHANNELS: usize = 2;
const MAX_CROSSFADE_SAMPLES: usize = 4096;
const DEFAULT_CROSSFADE_SAMPLES: usize = 256;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_GAIN_DB: f64 = -48.0;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_KAISER_BETA: f64 = 0.0;
const MAX_KAISER_BETA: f64 = 16.0;
const MIN_ATTENUATION_DB: f64 = 20.0;
const MAX_ATTENUATION_DB: f64 = 140.0;
const MIN_BLEND_RATIO: f64 = 0.0;
const MAX_BLEND_RATIO: f64 = 1.0;
const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 1200.0;
const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * core::f64::consts::PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const EPSILON: f64 = 1.0e-15;
const DENORM_GUARD: f64 = 1.0e-24;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DB_FLOOR: f64 = -160.0;
const LINEAR_FLOOR: f64 = 1.0e-8;
const MAX_SLOPE_ORDER: u8 = 4;

pub fn max_taps() -> usize {
    MAX_TAPS
}

pub fn min_taps() -> usize {
    MIN_TAPS
}

pub fn max_bands() -> usize {
    MAX_BANDS
}

pub fn max_channels() -> usize {
    MAX_CHANNELS
}

pub fn min_sample_rate() -> f64 {
    MIN_SAMPLE_RATE
}

pub fn max_sample_rate() -> f64 {
    MAX_SAMPLE_RATE
}

pub fn max_kaiser_beta() -> f64 {
    MAX_KAISER_BETA
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 {
        -x
    } else if x == 0.0 {
        0.0
    } else {
        x
    }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        lo
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn clamp_usize(x: usize, lo: usize, hi: usize) -> usize {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let truncated = x as i64 as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

fn ceil_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let truncated = x as i64 as f64;
    if truncated < x {
        truncated + 1.0
    } else {
        truncated
    }
}

fn round_nearest_usize(x: f64) -> usize {
    if !x.is_finite() || x <= 0.0 {
        return 0;
    }
    floor_f64(x + 0.5) as usize
}

fn sanitize_sample(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if abs_f64(x) < DENORM_GUARD {
        (0.0, false)
    } else {
        (x, false)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut guess = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x;
    }
    let mut i = 0usize;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn reduce_angle_quadrant(x: f64) -> (f64, i64) {
    let inv_half_pi = 2.0 / PI;
    let k_float = floor_f64(x * inv_half_pi + 0.5);
    let k = k_float as i64;
    let r = x - k_float * HALF_PI;
    (r, k)
}

fn sin_poly(r: f64) -> f64 {
    let r2 = r * r;
    r * (1.0
        - r2 * (1.0 / 6.0
            - r2 * (1.0 / 120.0
                - r2 * (1.0 / 5_040.0
                    - r2 * (1.0 / 362_880.0
                        - r2 * (1.0 / 39_916_800.0 - r2 * (1.0 / 6_227_020_800.0)))))))
}

fn cos_poly(r: f64) -> f64 {
    let r2 = r * r;
    1.0 - r2
        * (0.5
            - r2 * (1.0 / 24.0
                - r2 * (1.0 / 720.0
                    - r2 * (1.0 / 40_320.0
                        - r2 * (1.0 / 3_628_800.0 - r2 * (1.0 / 479_001_600.0))))))
}

fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let wrapped = x - floor_f64((x + PI) / TWO_PI) * TWO_PI;
    let (r, k) = reduce_angle_quadrant(wrapped);
    match k.rem_euclid(4) {
        0 => sin_poly(r),
        1 => cos_poly(r),
        2 => -sin_poly(r),
        _ => -cos_poly(r),
    }
}

fn cos_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let wrapped = x - floor_f64((x + PI) / TWO_PI) * TWO_PI;
    let (r, k) = reduce_angle_quadrant(wrapped);
    match k.rem_euclid(4) {
        0 => cos_poly(r),
        1 => -sin_poly(r),
        2 => -cos_poly(r),
        _ => sin_poly(r),
    }
}

fn sinc_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = abs_f64(x);
    if ax < 1.0e-7 {
        let px = PI * x;
        let px2 = px * px;
        return 1.0 - px2 / 6.0 + (px2 * px2) / 120.0;
    }
    let px = PI * x;
    sin_f64(px) / px
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -708.0 {
        return 0.0;
    }
    let k_float = floor_f64(x * INV_LN_2 + 0.5);
    let k = k_float as i32;
    let r = x - k_float * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return DB_FLOOR;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = y;
    let mut k = 1usize;
    while k <= 16 {
        power *= y2;
        let term = power / ((2 * k + 1) as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= DB_FLOOR {
        return 0.0;
    }
    pow10_f64(db / 20.0)
}

fn linear_to_db(lin: f64) -> f64 {
    let mag = abs_f64(lin);
    if !mag.is_finite() || mag <= LINEAR_FLOOR {
        return DB_FLOOR;
    }
    20.0 * ln_f64(mag) / LN_10
}

fn atan_core(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1usize;
    while k <= 20 {
        term *= -x2;
        let add = term / ((2 * k + 1) as f64);
        sum += add;
        if abs_f64(add) < 1.0e-15 {
            break;
        }
        k += 1;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() {
            -HALF_PI
        } else {
            HALF_PI
        };
    }
    let ax = abs_f64(x);
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    if ax > 1.0 {
        sign * (HALF_PI - atan_f64(1.0 / ax))
    } else if ax > 0.41421356237309503 {
        let reduced = (ax - 1.0) / (ax + 1.0);
        sign * (QUARTER_PI + atan_core(reduced))
    } else {
        sign * atan_core(ax)
    }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if x == 0.0 && y > 0.0 {
        HALF_PI
    } else if x == 0.0 && y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

fn bessel_i0_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if !ax.is_finite() {
        return f64::MAX;
    }
    if ax < 18.0 {
        let half_x = 0.5 * ax;
        let half_x_sq = half_x * half_x;
        let mut sum = 1.0;
        let mut term = 1.0;
        let mut k = 1usize;
        while k <= 60 {
            let kf = k as f64;
            term *= half_x_sq / (kf * kf);
            sum += term;
            if term <= sum * 1.0e-15 {
                break;
            }
            k += 1;
        }
        sum
    } else {
        let inv_8x = 1.0 / (8.0 * ax);
        let poly = 1.0
            + inv_8x
                * (1.0 + inv_8x * (4.5 + inv_8x * (37.5 + inv_8x * (420.0 + inv_8x * 5859.0))));
        exp_f64(ax) * poly / sqrt_f64(TWO_PI * ax)
    }
}

fn bessel_i0_ratio_f64(x: f64, beta: f64) -> f64 {
    if beta <= 0.0 {
        return 1.0;
    }
    let ax = abs_f64(x);
    if ax > beta {
        return 0.0;
    }
    if beta < 18.0 {
        let denom = bessel_i0_f64(beta);
        if denom <= 0.0 || !denom.is_finite() {
            0.0
        } else {
            bessel_i0_f64(ax) / denom
        }
    } else {
        let inv_8a = if ax > 1.0 { 1.0 / (8.0 * ax) } else { 0.0 };
        let inv_8b = 1.0 / (8.0 * beta);
        let poly_b = 1.0
            + inv_8b
                * (1.0 + inv_8b * (4.5 + inv_8b * (37.5 + inv_8b * (420.0 + inv_8b * 5859.0))));
        if ax < 18.0 {
            let num = bessel_i0_f64(ax);
            let scaled_denom = poly_b / sqrt_f64(TWO_PI * beta);
            num * exp_f64(-beta) / scaled_denom
        } else {
            let poly_a = 1.0
                + inv_8a
                    * (1.0 + inv_8a * (4.5 + inv_8a * (37.5 + inv_8a * (420.0 + inv_8a * 5859.0))));
            exp_f64(ax - beta) * (poly_a / poly_b) * sqrt_f64(beta / ax)
        }
    }
}

fn fnv1a_step_u64(hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut h = hash;
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(FNV1A_PRIME);
        i += 1;
    }
    h
}

fn fnv1a_step_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_step_u64(hash, normalized.to_bits())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirEqError {
    InvalidSampleRate,
    InvalidTapCount,
    TapCountMustBeOdd,
    InvalidFrequency,
    FrequencyAboveNyquist,
    InvalidGainDb,
    InvalidQ,
    InvalidKaiserBeta,
    InvalidAttenuationDb,
    InvalidTransitionWidth,
    InvalidBandIndex,
    InvalidBandCount,
    InvalidBlendRatio,
    InvalidCrossoverFrequency,
    InvalidSlopeOrder,
    InvalidChannelCount,
    InvalidBufferSize,
    InvalidCrossfadeSamples,
    NonFiniteParameter,
    InvalidTimeConstant,
    UninitializedKernel,
}

impl FirEqError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidTapCount => "滤波器抽头数超出允许范围（5 至 513）",
            Self::TapCountMustBeOdd => "线性相位对称 FIR 抽头数必须为奇数",
            Self::InvalidFrequency => "频率参数必须为有限正值且不低于 10 Hz",
            Self::FrequencyAboveNyquist => "截止或中心频率必须严格低于奈奎斯特频率",
            Self::InvalidGainDb => "增益超出允许范围（-48 dB 至 +24 dB）",
            Self::InvalidQ => "品质因数 Q 超出允许范围（0.1 至 24.0）",
            Self::InvalidKaiserBeta => "凯撒窗形状参数 Beta 超出允许范围（0.0 至 16.0）",
            Self::InvalidAttenuationDb => "阻带衰减目标超出允许范围（20 dB 至 140 dB）",
            Self::InvalidTransitionWidth => "过渡带宽度必须为有限正值且小于奈奎斯特频率",
            Self::InvalidBandIndex => "频段索引超出有效范围（0 至 7）",
            Self::InvalidBandCount => "激活频段数量超过上限（8）",
            Self::InvalidBlendRatio => "预振铃混合比例必须位于 0.0 至 1.0 之间",
            Self::InvalidCrossoverFrequency => "预振铃分频频率超出允许范围（40 Hz 至 1200 Hz）",
            Self::InvalidSlopeOrder => "分频阶数必须位于 1 至 4 之间",
            Self::InvalidChannelCount => "声道数量仅支持 1（单声道）或 2（立体声）",
            Self::InvalidBufferSize => "输入与输出缓冲长度不一致或为空",
            Self::InvalidCrossfadeSamples => "内核交叉淡化采样数超出允许范围（1 至 4096）",
            Self::NonFiniteParameter => "参数包含 NaN 或无穷大非有限值",
            Self::InvalidTimeConstant => "时间常数必须为有限非负值",
            Self::UninitializedKernel => "FIR 滤波器内核尚未初始化",
        }
    }
}

impl fmt::Display for FirEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for FirEqError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirFilterKind {
    LowPass,
    HighPass,
    BandPass,
    BandStop,
    PeakingBell,
    LowShelf,
    HighShelf,
    Tilt,
    AllPass,
    Notch,
}

impl FirFilterKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LowPass => "低通",
            Self::HighPass => "高通",
            Self::BandPass => "带通",
            Self::BandStop => "带阻",
            Self::PeakingBell => "峰值钟形",
            Self::LowShelf => "低架",
            Self::HighShelf => "高架",
            Self::Tilt => "倾斜均衡",
            Self::AllPass => "全通",
            Self::Notch => "陷波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowKind {
    Kaiser,
    Hann,
    BlackmanHarris,
    Hamming,
    Rectangular,
}

impl WindowKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Kaiser => "凯撒窗",
            Self::Hann => "汉宁窗",
            Self::BlackmanHarris => "四项布莱克曼哈里斯窗",
            Self::Hamming => "汉明窗",
            Self::Rectangular => "矩形窗",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseBlendMode {
    PureLinearPhase,
    HybridLowFreqMinPhase,
    AdaptiveTransientBlend,
}

impl PhaseBlendMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PureLinearPhase => "纯线性相位",
            Self::HybridLowFreqMinPhase => "低频最小相位混合",
            Self::AdaptiveTransientBlend => "自适应瞬态预振铃抑制",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GainNormalizationMode {
    None,
    UnityDc,
    UnityNyquist,
    PeakLimit,
    EnergyMatch,
}

impl GainNormalizationMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "不归一化",
            Self::UnityDc => "直流单位增益",
            Self::UnityNyquist => "奈奎斯特单位增益",
            Self::PeakLimit => "峰值限幅归一化",
            Self::EnergyMatch => "能量匹配归一化",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualityPreset {
    LowLatency65,
    Balanced129,
    Mastering257,
    UltraPrecision513,
}

impl QualityPreset {
    pub fn tap_count(&self) -> usize {
        match self {
            Self::LowLatency65 => 65,
            Self::Balanced129 => 129,
            Self::Mastering257 => 257,
            Self::UltraPrecision513 => 513,
        }
    }

    pub fn default_attenuation_db(&self) -> f64 {
        match self {
            Self::LowLatency65 => 60.0,
            Self::Balanced129 => 78.0,
            Self::Mastering257 => 96.0,
            Self::UltraPrecision513 => 112.0,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::LowLatency65 => "低延迟 65 抽头",
            Self::Balanced129 => "均衡 129 抽头",
            Self::Mastering257 => "母带级 257 抽头",
            Self::UltraPrecision513 => "超高精度 513 抽头",
        }
    }
}

fn validate_sample_rate(sample_rate: f64) -> Result<f64, FirEqError> {
    if !sample_rate.is_finite() {
        return Err(FirEqError::NonFiniteParameter);
    }
    if sample_rate < MIN_SAMPLE_RATE || sample_rate > MAX_SAMPLE_RATE {
        return Err(FirEqError::InvalidSampleRate);
    }
    Ok(sample_rate)
}

fn validate_tap_count(tap_count: usize) -> Result<usize, FirEqError> {
    if tap_count < MIN_TAPS || tap_count > MAX_TAPS {
        return Err(FirEqError::InvalidTapCount);
    }
    if tap_count.is_multiple_of(2) {
        return Err(FirEqError::TapCountMustBeOdd);
    }
    Ok(tap_count)
}

fn validate_frequency(freq_hz: f64, sample_rate: f64) -> Result<f64, FirEqError> {
    if !freq_hz.is_finite() {
        return Err(FirEqError::NonFiniteParameter);
    }
    if freq_hz < MIN_FREQ_HZ {
        return Err(FirEqError::InvalidFrequency);
    }
    if freq_hz >= 0.5 * sample_rate {
        return Err(FirEqError::FrequencyAboveNyquist);
    }
    Ok(freq_hz)
}

pub fn estimate_kaiser_beta(attenuation_db: f64) -> Result<f64, FirEqError> {
    if !attenuation_db.is_finite() {
        return Err(FirEqError::NonFiniteParameter);
    }
    if !(MIN_ATTENUATION_DB..=MAX_ATTENUATION_DB).contains(&attenuation_db) {
        return Err(FirEqError::InvalidAttenuationDb);
    }
    let beta = if attenuation_db > 50.0 {
        0.1102 * (attenuation_db - 8.7)
    } else if attenuation_db >= 21.0 {
        let diff = attenuation_db - 21.0;
        0.5842 * pow10_f64(0.4 * ln_f64(diff) / LN_10) + 0.07886 * diff
    } else {
        0.0
    };
    Ok(clamp_f64(beta, MIN_KAISER_BETA, MAX_KAISER_BETA))
}

pub fn estimate_tap_count(
    sample_rate: f64,
    transition_width_hz: f64,
    attenuation_db: f64,
) -> Result<usize, FirEqError> {
    validate_sample_rate(sample_rate)?;
    if !transition_width_hz.is_finite() || !attenuation_db.is_finite() {
        return Err(FirEqError::NonFiniteParameter);
    }
    if transition_width_hz <= 0.0 || transition_width_hz >= 0.5 * sample_rate {
        return Err(FirEqError::InvalidTransitionWidth);
    }
    if !(MIN_ATTENUATION_DB..=MAX_ATTENUATION_DB).contains(&attenuation_db) {
        return Err(FirEqError::InvalidAttenuationDb);
    }
    let raw = ceil_f64(((attenuation_db - 7.95) * sample_rate) / (14.36 * transition_width_hz));
    let mut taps = clamp_usize(raw as usize + 1, MIN_TAPS, MAX_TAPS);
    if taps.is_multiple_of(2) {
        if taps < MAX_TAPS {
            taps += 1;
        } else {
            taps -= 1;
        }
    }
    Ok(taps)
}

pub fn compute_window_sample(
    window_kind: WindowKind,
    index: usize,
    tap_count: usize,
    beta: f64,
) -> f64 {
    if tap_count <= 1 || index >= tap_count {
        return 0.0;
    }
    let n_minus_1 = (tap_count - 1) as f64;
    let nf = index as f64;
    match window_kind {
        WindowKind::Rectangular => 1.0,
        WindowKind::Hann => 0.5 * (1.0 - cos_f64(TWO_PI * nf / n_minus_1)),
        WindowKind::Hamming => 0.54 - 0.46 * cos_f64(TWO_PI * nf / n_minus_1),
        WindowKind::BlackmanHarris => {
            let phase = TWO_PI * nf / n_minus_1;
            0.35875 - 0.48829 * cos_f64(phase) + 0.14128 * cos_f64(2.0 * phase)
                - 0.01168 * cos_f64(3.0 * phase)
        }
        WindowKind::Kaiser => {
            let ratio = 2.0 * nf / n_minus_1 - 1.0;
            let rad = max_f64(0.0, 1.0 - ratio * ratio);
            let arg = beta * sqrt_f64(rad);
            bessel_i0_ratio_f64(arg, beta)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KaiserWindowMetrics {
    pub tap_count: usize,
    pub beta: f64,
    pub center_index: usize,
    pub coherent_gain: f64,
    pub noise_bandwidth_bins: f64,
    pub processing_gain_db: f64,
    pub estimated_sidelobe_db: f64,
    pub symmetry_error: f64,
    pub checksum: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct KaiserWindowBuffer {
    samples: [f64; MAX_TAPS],
    tap_count: usize,
    beta: f64,
    window_kind: WindowKind,
}

impl KaiserWindowBuffer {
    pub fn new_zero() -> Self {
        Self {
            samples: [0.0; MAX_TAPS],
            tap_count: DEFAULT_TAPS,
            beta: 0.0,
            window_kind: WindowKind::Kaiser,
        }
    }

    pub fn build(window_kind: WindowKind, tap_count: usize, beta: f64) -> Result<Self, FirEqError> {
        validate_tap_count(tap_count)?;
        if !beta.is_finite() {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(MIN_KAISER_BETA..=MAX_KAISER_BETA).contains(&beta) {
            return Err(FirEqError::InvalidKaiserBeta);
        }
        let mut buf = Self {
            samples: [0.0; MAX_TAPS],
            tap_count,
            beta,
            window_kind,
        };
        let half = tap_count / 2;
        let mut i = 0usize;
        while i <= half {
            let w = compute_window_sample(window_kind, i, tap_count, beta);
            buf.samples[i] = w;
            buf.samples[tap_count - 1 - i] = w;
            i += 1;
        }
        Ok(buf)
    }

    pub fn from_attenuation(tap_count: usize, attenuation_db: f64) -> Result<Self, FirEqError> {
        let beta = estimate_kaiser_beta(attenuation_db)?;
        Self::build(WindowKind::Kaiser, tap_count, beta)
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn beta(&self) -> f64 {
        self.beta
    }

    pub fn window_kind(&self) -> WindowKind {
        self.window_kind
    }

    pub fn sample_at(&self, index: usize) -> f64 {
        if index < self.tap_count {
            self.samples[index]
        } else {
            0.0
        }
    }

    pub fn as_slice(&self) -> &[f64] {
        &self.samples[..self.tap_count]
    }

    pub fn metrics(&self) -> KaiserWindowMetrics {
        let n = self.tap_count as f64;
        let mut sum = 0.0;
        let mut sum_sq = 0.0;
        let mut sym_err = 0.0;
        let mut hash = FNV1A_OFFSET;
        let mut i = 0usize;
        while i < self.tap_count {
            let w = self.samples[i];
            sum += w;
            sum_sq += w * w;
            let mirror = self.samples[self.tap_count - 1 - i];
            sym_err = max_f64(sym_err, abs_f64(w - mirror));
            hash = fnv1a_step_f64(hash, w);
            i += 1;
        }
        let coherent_gain = if n > 0.0 { sum / n } else { 0.0 };
        let noise_bandwidth_bins = if sum > EPSILON {
            n * sum_sq / (sum * sum)
        } else {
            1.0
        };
        let processing_gain_db = if noise_bandwidth_bins > EPSILON {
            10.0 * ln_f64(n / noise_bandwidth_bins) / LN_10
        } else {
            0.0
        };
        let estimated_sidelobe_db = match self.window_kind {
            WindowKind::Rectangular => -13.3,
            WindowKind::Hann => -31.5,
            WindowKind::Hamming => -42.7,
            WindowKind::BlackmanHarris => -92.0,
            WindowKind::Kaiser => {
                if self.beta <= 0.0 {
                    -13.3
                } else {
                    -(self.beta / 0.1102 + 8.7)
                }
            }
        };
        KaiserWindowMetrics {
            tap_count: self.tap_count,
            beta: self.beta,
            center_index: self.tap_count / 2,
            coherent_gain,
            noise_bandwidth_bins,
            processing_gain_db,
            estimated_sidelobe_db,
            symmetry_error: sym_err,
            checksum: hash,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqBandSpec {
    pub enabled: bool,
    pub kind: FirFilterKind,
    pub freq_hz: f64,
    pub freq_high_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

impl EqBandSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            kind: FirFilterKind::PeakingBell,
            freq_hz: 1_000.0,
            freq_high_hz: 2_000.0,
            gain_db: 0.0,
            q: 1.0,
        }
    }

    pub fn low_pass(cutoff_hz: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::LowPass,
            freq_hz: cutoff_hz,
            freq_high_hz: cutoff_hz,
            gain_db: 0.0,
            q: 0.7071,
        }
    }

    pub fn high_pass(cutoff_hz: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::HighPass,
            freq_hz: cutoff_hz,
            freq_high_hz: cutoff_hz,
            gain_db: 0.0,
            q: 0.7071,
        }
    }

    pub fn band_pass(low_hz: f64, high_hz: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::BandPass,
            freq_hz: low_hz,
            freq_high_hz: high_hz,
            gain_db: 0.0,
            q: 1.0,
        }
    }

    pub fn band_stop(low_hz: f64, high_hz: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::BandStop,
            freq_hz: low_hz,
            freq_high_hz: high_hz,
            gain_db: 0.0,
            q: 1.0,
        }
    }

    pub fn peaking(freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::PeakingBell,
            freq_hz,
            freq_high_hz: freq_hz,
            gain_db,
            q,
        }
    }

    pub fn low_shelf(freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::LowShelf,
            freq_hz,
            freq_high_hz: freq_hz,
            gain_db,
            q,
        }
    }

    pub fn high_shelf(freq_hz: f64, gain_db: f64, q: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::HighShelf,
            freq_hz,
            freq_high_hz: freq_hz,
            gain_db,
            q,
        }
    }

    pub fn tilt(pivot_hz: f64, gain_db: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::Tilt,
            freq_hz: pivot_hz,
            freq_high_hz: pivot_hz,
            gain_db,
            q: 0.7071,
        }
    }

    pub fn notch(freq_hz: f64, q: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::Notch,
            freq_hz,
            freq_high_hz: freq_hz,
            gain_db: -36.0,
            q,
        }
    }

    pub fn all_pass(freq_hz: f64) -> Self {
        Self {
            enabled: true,
            kind: FirFilterKind::AllPass,
            freq_hz,
            freq_high_hz: freq_hz,
            gain_db: 0.0,
            q: 1.0,
        }
    }

    pub fn validate(&self, sample_rate: f64) -> Result<(), FirEqError> {
        validate_sample_rate(sample_rate)?;
        if !self.enabled {
            return Ok(());
        }
        validate_frequency(self.freq_hz, sample_rate)?;
        if !self.gain_db.is_finite() || !self.q.is_finite() || !self.freq_high_hz.is_finite() {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.gain_db) {
            return Err(FirEqError::InvalidGainDb);
        }
        if !(MIN_Q..=MAX_Q).contains(&self.q) {
            return Err(FirEqError::InvalidQ);
        }
        if matches!(self.kind, FirFilterKind::BandPass | FirFilterKind::BandStop) {
            validate_frequency(self.freq_high_hz, sample_rate)?;
            if self.freq_high_hz <= self.freq_hz {
                return Err(FirEqError::InvalidFrequency);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EqBandDesignConfig {
    pub sample_rate: f64,
    pub tap_count: usize,
    pub window_kind: WindowKind,
    pub kaiser_beta: f64,
    pub norm_mode: GainNormalizationMode,
    pub bands: [EqBandSpec; MAX_BANDS],
    pub band_count: usize,
}

impl EqBandDesignConfig {
    pub fn default_flat(sample_rate: f64) -> Result<Self, FirEqError> {
        validate_sample_rate(sample_rate)?;
        Ok(Self {
            sample_rate,
            tap_count: DEFAULT_TAPS,
            window_kind: WindowKind::Kaiser,
            kaiser_beta: estimate_kaiser_beta(78.0)?,
            norm_mode: GainNormalizationMode::None,
            bands: [EqBandSpec::disabled(); MAX_BANDS],
            band_count: 0,
        })
    }

    pub fn from_preset(sample_rate: f64, preset: QualityPreset) -> Result<Self, FirEqError> {
        validate_sample_rate(sample_rate)?;
        Ok(Self {
            sample_rate,
            tap_count: preset.tap_count(),
            window_kind: WindowKind::Kaiser,
            kaiser_beta: estimate_kaiser_beta(preset.default_attenuation_db())?,
            norm_mode: GainNormalizationMode::None,
            bands: [EqBandSpec::disabled(); MAX_BANDS],
            band_count: 0,
        })
    }

    pub fn set_band(&mut self, index: usize, band: EqBandSpec) -> Result<(), FirEqError> {
        if index >= MAX_BANDS {
            return Err(FirEqError::InvalidBandIndex);
        }
        band.validate(self.sample_rate)?;
        self.bands[index] = band;
        if index + 1 > self.band_count {
            self.band_count = index + 1;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), FirEqError> {
        validate_sample_rate(self.sample_rate)?;
        validate_tap_count(self.tap_count)?;
        if !self.kaiser_beta.is_finite() {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(MIN_KAISER_BETA..=MAX_KAISER_BETA).contains(&self.kaiser_beta) {
            return Err(FirEqError::InvalidKaiserBeta);
        }
        if self.band_count > MAX_BANDS {
            return Err(FirEqError::InvalidBandCount);
        }
        let mut i = 0usize;
        while i < self.band_count {
            self.bands[i].validate(self.sample_rate)?;
            i += 1;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupDelayReport {
    pub tap_count: usize,
    pub sample_rate: f64,
    pub delay_samples_exact: f64,
    pub delay_samples_int: usize,
    pub is_half_sample_delay: bool,
    pub delay_ms: f64,
    pub pre_ringing_window_ms: f64,
    pub latency_compensation_samples: u32,
}

impl GroupDelayReport {
    pub fn compute(tap_count: usize, sample_rate: f64) -> Result<Self, FirEqError> {
        validate_sample_rate(sample_rate)?;
        if tap_count < MIN_TAPS || tap_count > MAX_TAPS {
            return Err(FirEqError::InvalidTapCount);
        }
        let delay_samples_exact = 0.5 * ((tap_count - 1) as f64);
        let delay_samples_int = (tap_count - 1) / 2;
        let is_half_sample_delay = tap_count.is_multiple_of(2);
        let delay_ms = delay_samples_exact * 1000.0 / sample_rate;
        let pre_ringing_window_ms = delay_ms;
        let latency_compensation_samples = round_nearest_usize(delay_samples_exact) as u32;
        Ok(Self {
            tap_count,
            sample_rate,
            delay_samples_exact,
            delay_samples_int,
            is_half_sample_delay,
            delay_ms,
            pre_ringing_window_ms,
            latency_compensation_samples,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirKernelMetrics {
    pub tap_count: usize,
    pub dc_gain: f64,
    pub nyquist_gain: f64,
    pub l1_norm: f64,
    pub l2_norm: f64,
    pub max_abs_coeff: f64,
    pub symmetry_error: f64,
    pub pre_ringing_energy_ratio: f64,
    pub checksum: u64,
}

fn ideal_lowpass_sample(delta_n: f64, fc_norm: f64) -> f64 {
    2.0 * fc_norm * sinc_f64(2.0 * fc_norm * delta_n)
}

fn ideal_highpass_sample(delta_n: f64, fc_norm: f64) -> f64 {
    let dirac = if abs_f64(delta_n) < EPSILON { 1.0 } else { 0.0 };
    dirac - ideal_lowpass_sample(delta_n, fc_norm)
}

fn ideal_bandpass_sample(delta_n: f64, f_low_norm: f64, f_high_norm: f64) -> f64 {
    ideal_lowpass_sample(delta_n, f_high_norm) - ideal_lowpass_sample(delta_n, f_low_norm)
}

fn ideal_bandstop_sample(delta_n: f64, f_low_norm: f64, f_high_norm: f64) -> f64 {
    let dirac = if abs_f64(delta_n) < EPSILON { 1.0 } else { 0.0 };
    dirac - ideal_bandpass_sample(delta_n, f_low_norm, f_high_norm)
}

fn band_target_magnitude(band: &EqBandSpec, freq_hz: f64, sample_rate: f64) -> f64 {
    if !band.enabled {
        return 1.0;
    }
    let f = max_f64(freq_hz, 1.0);
    let nyquist = 0.5 * sample_rate;
    let linear_gain = db_to_linear(band.gain_db);
    match band.kind {
        FirFilterKind::AllPass => 1.0,
        FirFilterKind::LowPass => {
            if f <= band.freq_hz {
                1.0
            } else {
                0.0
            }
        }
        FirFilterKind::HighPass => {
            if f >= band.freq_hz {
                1.0
            } else {
                0.0
            }
        }
        FirFilterKind::BandPass => {
            if f >= band.freq_hz && f <= band.freq_high_hz {
                1.0
            } else {
                0.0
            }
        }
        FirFilterKind::BandStop => {
            if f >= band.freq_hz && f <= band.freq_high_hz {
                0.0
            } else {
                1.0
            }
        }
        FirFilterKind::PeakingBell => {
            let log_ratio = ln_f64(f / band.freq_hz) / LN_2;
            let bw_oct = 1.0 / max_f64(band.q, MIN_Q);
            let u = log_ratio / (0.5 * bw_oct);
            let bell = exp_f64(-0.5 * u * u);
            1.0 + (linear_gain - 1.0) * bell
        }
        FirFilterKind::LowShelf => {
            let log_ratio = ln_f64(f / band.freq_hz) / LN_2;
            let steepness = clamp_f64(band.q * 2.2, 0.5, 10.0);
            let x = steepness * log_ratio;
            let trans = 1.0 / (1.0 + exp_f64(x));
            1.0 + (linear_gain - 1.0) * trans
        }
        FirFilterKind::HighShelf => {
            let log_ratio = ln_f64(f / band.freq_hz) / LN_2;
            let steepness = clamp_f64(band.q * 2.2, 0.5, 10.0);
            let x = -steepness * log_ratio;
            let trans = 1.0 / (1.0 + exp_f64(x));
            1.0 + (linear_gain - 1.0) * trans
        }
        FirFilterKind::Tilt => {
            let max_oct = max_f64(ln_f64(nyquist / band.freq_hz) / LN_2, 1.0);
            let norm_oct = clamp_f64((ln_f64(f / band.freq_hz) / LN_2) / max_oct, -1.0, 1.0);
            db_to_linear(0.5 * band.gain_db * norm_oct)
        }
        FirFilterKind::Notch => {
            let log_ratio = ln_f64(f / band.freq_hz) / LN_2;
            let bw_oct = 0.5 / max_f64(band.q, MIN_Q);
            let u = log_ratio / max_f64(bw_oct, 0.02);
            let dip = exp_f64(-u * u);
            clamp_f64(1.0 - (1.0 - linear_gain) * dip, 0.0, 1.0)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FirKernel {
    coeffs: [f64; MAX_TAPS],
    tap_count: usize,
    sample_rate: f64,
    initialized: bool,
    metrics: FirKernelMetrics,
}

impl FirKernel {
    pub fn uninitialized() -> Self {
        Self {
            coeffs: [0.0; MAX_TAPS],
            tap_count: DEFAULT_TAPS,
            sample_rate: 48_000.0,
            initialized: false,
            metrics: FirKernelMetrics {
                tap_count: DEFAULT_TAPS,
                dc_gain: 0.0,
                nyquist_gain: 0.0,
                l1_norm: 0.0,
                l2_norm: 0.0,
                max_abs_coeff: 0.0,
                symmetry_error: 0.0,
                pre_ringing_energy_ratio: 0.0,
                checksum: FNV1A_OFFSET,
            },
        }
    }

    pub fn design_delta(sample_rate: f64, tap_count: usize) -> Result<Self, FirEqError> {
        validate_sample_rate(sample_rate)?;
        validate_tap_count(tap_count)?;
        let mut kernel = Self::uninitialized();
        kernel.tap_count = tap_count;
        kernel.sample_rate = sample_rate;
        kernel.coeffs[tap_count / 2] = 1.0;
        kernel.initialized = true;
        kernel.refresh_metrics();
        Ok(kernel)
    }

    pub fn design_single_band(
        sample_rate: f64,
        tap_count: usize,
        window_kind: WindowKind,
        kaiser_beta: f64,
        band: &EqBandSpec,
    ) -> Result<Self, FirEqError> {
        let mut cfg = EqBandDesignConfig::default_flat(sample_rate)?;
        cfg.tap_count = tap_count;
        cfg.window_kind = window_kind;
        cfg.kaiser_beta = kaiser_beta;
        cfg.set_band(0, *band)?;
        Self::design_from_config(&cfg)
    }

    pub fn design_from_config(cfg: &EqBandDesignConfig) -> Result<Self, FirEqError> {
        cfg.validate()?;
        let window = KaiserWindowBuffer::build(cfg.window_kind, cfg.tap_count, cfg.kaiser_beta)?;
        let mut kernel = Self::uninitialized();
        kernel.tap_count = cfg.tap_count;
        kernel.sample_rate = cfg.sample_rate;
        let center = cfg.tap_count / 2;
        let mut enabled_count = 0usize;
        let mut single_idx = 0usize;
        let mut b = 0usize;
        while b < cfg.band_count {
            if cfg.bands[b].enabled {
                enabled_count += 1;
                single_idx = b;
            }
            b += 1;
        }
        if enabled_count == 0 {
            kernel.coeffs[center] = 1.0;
            kernel.initialized = true;
            kernel.refresh_metrics();
            return Ok(kernel);
        }
        let use_analytic_sinc = enabled_count == 1
            && matches!(
                cfg.bands[single_idx].kind,
                FirFilterKind::LowPass
                    | FirFilterKind::HighPass
                    | FirFilterKind::BandPass
                    | FirFilterKind::BandStop
                    | FirFilterKind::AllPass
            );
        if use_analytic_sinc {
            let band = &cfg.bands[single_idx];
            let fc_norm = band.freq_hz / cfg.sample_rate;
            let fh_norm = band.freq_high_hz / cfg.sample_rate;
            let mut i = 0usize;
            while i <= center {
                let dn = (i as f64) - (center as f64);
                let ideal = match band.kind {
                    FirFilterKind::LowPass => ideal_lowpass_sample(dn, fc_norm),
                    FirFilterKind::HighPass => ideal_highpass_sample(dn, fc_norm),
                    FirFilterKind::BandPass => ideal_bandpass_sample(dn, fc_norm, fh_norm),
                    FirFilterKind::BandStop => ideal_bandstop_sample(dn, fc_norm, fh_norm),
                    _ => {
                        if abs_f64(dn) < EPSILON {
                            1.0
                        } else {
                            0.0
                        }
                    }
                };
                let w = window.sample_at(i);
                let val = ideal * w;
                kernel.coeffs[i] = val;
                kernel.coeffs[cfg.tap_count - 1 - i] = val;
                i += 1;
            }
        } else {
            let num_bins = 256usize;
            let inv_bins = 1.0 / (num_bins as f64);
            let mut mag_bins = [1.0f64; 257];
            let mut k = 0usize;
            while k <= num_bins {
                let freq = (k as f64) * 0.5 * cfg.sample_rate * inv_bins;
                let mut total_mag = 1.0;
                let mut bi = 0usize;
                while bi < cfg.band_count {
                    if cfg.bands[bi].enabled {
                        total_mag *= band_target_magnitude(&cfg.bands[bi], freq, cfg.sample_rate);
                    }
                    bi += 1;
                }
                mag_bins[k] = clamp_f64(total_mag, 0.0, 32.0);
                k += 1;
            }
            let mut i = 0usize;
            while i <= center {
                let m = (center - i) as f64;
                let mut acc = 0.5 * mag_bins[0];
                let mut ki = 1usize;
                while ki < num_bins {
                    let theta = PI * (ki as f64) * inv_bins * m;
                    acc += mag_bins[ki] * cos_f64(theta);
                    ki += 1;
                }
                let nyq_sign = if (center - i).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                acc += 0.5 * mag_bins[num_bins] * nyq_sign;
                let ideal = acc * inv_bins;
                let val = ideal * window.sample_at(i);
                kernel.coeffs[i] = val;
                kernel.coeffs[cfg.tap_count - 1 - i] = val;
                i += 1;
            }
        }
        kernel.enforce_even_symmetry();
        kernel.apply_normalization(cfg.norm_mode);
        kernel.initialized = true;
        kernel.refresh_metrics();
        Ok(kernel)
    }

    pub fn enforce_even_symmetry(&mut self) {
        let half = self.tap_count / 2;
        let mut i = 0usize;
        while i < half {
            let j = self.tap_count - 1 - i;
            let avg = 0.5 * (self.coeffs[i] + self.coeffs[j]);
            self.coeffs[i] = avg;
            self.coeffs[j] = avg;
            i += 1;
        }
    }

    pub fn apply_normalization(&mut self, mode: GainNormalizationMode) {
        let scale = match mode {
            GainNormalizationMode::None => 1.0,
            GainNormalizationMode::UnityDc => {
                let mut sum = 0.0;
                let mut i = 0usize;
                while i < self.tap_count {
                    sum += self.coeffs[i];
                    i += 1;
                }
                if abs_f64(sum) > EPSILON {
                    1.0 / sum
                } else {
                    1.0
                }
            }
            GainNormalizationMode::UnityNyquist => {
                let mut sum = 0.0;
                let mut i = 0usize;
                while i < self.tap_count {
                    let sign = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
                    sum += sign * self.coeffs[i];
                    i += 1;
                }
                if abs_f64(sum) > EPSILON {
                    1.0 / sum
                } else {
                    1.0
                }
            }
            GainNormalizationMode::PeakLimit => {
                let mut peak = 0.0;
                let mut i = 0usize;
                while i < self.tap_count {
                    peak = max_f64(peak, abs_f64(self.coeffs[i]));
                    i += 1;
                }
                if peak > 1.0 { 1.0 / peak } else { 1.0 }
            }
            GainNormalizationMode::EnergyMatch => {
                let mut sum_sq = 0.0;
                let mut i = 0usize;
                while i < self.tap_count {
                    let c = self.coeffs[i];
                    sum_sq += c * c;
                    i += 1;
                }
                let l2 = sqrt_f64(sum_sq);
                if l2 > EPSILON { 1.0 / l2 } else { 1.0 }
            }
        };
        if abs_f64(scale - 1.0) > EPSILON {
            let mut i = 0usize;
            while i < self.tap_count {
                self.coeffs[i] *= scale;
                i += 1;
            }
        }
    }

    pub fn refresh_metrics(&mut self) {
        let center = self.tap_count / 2;
        let mut dc = 0.0;
        let mut nyq = 0.0;
        let mut l1 = 0.0;
        let mut sum_sq = 0.0;
        let mut pre_sq = 0.0;
        let mut max_abs = 0.0;
        let mut sym_err = 0.0;
        let mut hash = FNV1A_OFFSET;
        hash = fnv1a_step_u64(hash, self.tap_count as u64);
        let mut i = 0usize;
        while i < self.tap_count {
            let c = self.coeffs[i];
            dc += c;
            nyq += if i.is_multiple_of(2) { c } else { -c };
            let ac = abs_f64(c);
            l1 += ac;
            let c2 = c * c;
            sum_sq += c2;
            if i < center {
                pre_sq += c2;
            }
            max_abs = max_f64(max_abs, ac);
            let mirror = self.coeffs[self.tap_count - 1 - i];
            sym_err = max_f64(sym_err, abs_f64(c - mirror));
            hash = fnv1a_step_f64(hash, c);
            i += 1;
        }
        let pre_ringing_energy_ratio = if sum_sq > EPSILON {
            pre_sq / sum_sq
        } else {
            0.0
        };
        self.metrics = FirKernelMetrics {
            tap_count: self.tap_count,
            dc_gain: dc,
            nyquist_gain: nyq,
            l1_norm: l1,
            l2_norm: sqrt_f64(sum_sq),
            max_abs_coeff: max_abs,
            symmetry_error: sym_err,
            pre_ringing_energy_ratio,
            checksum: hash,
        };
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn coeff_at(&self, index: usize) -> f64 {
        if index < self.tap_count {
            self.coeffs[index]
        } else {
            0.0
        }
    }

    pub fn as_slice(&self) -> &[f64] {
        &self.coeffs[..self.tap_count]
    }

    pub fn metrics(&self) -> FirKernelMetrics {
        self.metrics
    }

    pub fn checksum_u64(&self) -> u64 {
        self.metrics.checksum
    }

    pub fn group_delay_report(&self) -> Result<GroupDelayReport, FirEqError> {
        GroupDelayReport::compute(self.tap_count, self.sample_rate)
    }

    pub fn frequency_response(&self, freq_hz: f64) -> (f64, f64) {
        let omega = TWO_PI * clamp_f64(freq_hz, 0.0, 0.5 * self.sample_rate) / self.sample_rate;
        let mut re = 0.0;
        let mut im = 0.0;
        let mut i = 0usize;
        while i < self.tap_count {
            let angle = omega * (i as f64);
            let c = self.coeffs[i];
            re += c * cos_f64(angle);
            im -= c * sin_f64(angle);
            i += 1;
        }
        (re, im)
    }

    pub fn magnitude_at_freq(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz);
        sqrt_f64(re * re + im * im)
    }

    pub fn magnitude_db_at_freq(&self, freq_hz: f64) -> f64 {
        linear_to_db(self.magnitude_at_freq(freq_hz))
    }

    pub fn phase_rad_at_freq(&self, freq_hz: f64) -> f64 {
        let (re, im) = self.frequency_response(freq_hz);
        atan2_f64(im, re)
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass_butterworth(sample_rate: f64, freq_hz: f64) -> Self {
        let omega = TWO_PI * clamp_f64(freq_hz, MIN_FREQ_HZ, 0.49 * sample_rate) / sample_rate;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);
        let alpha = sn / (2.0 * 0.7071067811865476);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - cs) * 0.5 * inv_a0,
            b1: (1.0 - cs) * inv_a0,
            b2: (1.0 - cs) * 0.5 * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass_butterworth(sample_rate: f64, freq_hz: f64) -> Self {
        let omega = TWO_PI * clamp_f64(freq_hz, MIN_FREQ_HZ, 0.49 * sample_rate) / sample_rate;
        let sn = sin_f64(omega);
        let cs = cos_f64(omega);
        let alpha = sn / (2.0 * 0.7071067811865476);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + cs) * 0.5 * inv_a0,
            b1: -(1.0 + cs) * inv_a0,
            b2: (1.0 + cs) * 0.5 * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        self.z1 = if abs_f64(next_z1) < DENORM_GUARD {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f64(next_z2) < DENORM_GUARD {
            0.0
        } else {
            next_z2
        };
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreRingingControlConfig {
    pub mode: PhaseBlendMode,
    pub crossover_hz: f64,
    pub blend_ratio: f64,
    pub transient_threshold_db: f64,
    pub transient_attack_ms: f64,
    pub transient_release_ms: f64,
    pub slope_order: u8,
}

impl PreRingingControlConfig {
    pub fn default_linear() -> Self {
        Self {
            mode: PhaseBlendMode::PureLinearPhase,
            crossover_hz: 160.0,
            blend_ratio: 0.0,
            transient_threshold_db: 6.0,
            transient_attack_ms: 1.5,
            transient_release_ms: 60.0,
            slope_order: 2,
        }
    }

    pub fn validate(&self, sample_rate: f64) -> Result<(), FirEqError> {
        validate_sample_rate(sample_rate)?;
        if !self.crossover_hz.is_finite()
            || !self.blend_ratio.is_finite()
            || !self.transient_threshold_db.is_finite()
            || !self.transient_attack_ms.is_finite()
            || !self.transient_release_ms.is_finite()
        {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.crossover_hz)
            || self.crossover_hz >= 0.45 * sample_rate
        {
            return Err(FirEqError::InvalidCrossoverFrequency);
        }
        if !(MIN_BLEND_RATIO..=MAX_BLEND_RATIO).contains(&self.blend_ratio) {
            return Err(FirEqError::InvalidBlendRatio);
        }
        if self.transient_attack_ms < 0.0 || self.transient_release_ms < 0.0 {
            return Err(FirEqError::InvalidTimeConstant);
        }
        if self.slope_order < 1 || self.slope_order > MAX_SLOPE_ORDER {
            return Err(FirEqError::InvalidSlopeOrder);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct TransientDetector {
    fast_env: f64,
    slow_env: f64,
    activity: f64,
    fast_coeff: f64,
    slow_coeff: f64,
    release_coeff: f64,
    threshold_db: f64,
}

impl TransientDetector {
    fn new(sample_rate: f64, threshold_db: f64, attack_ms: f64, release_ms: f64) -> Self {
        let mut det = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            activity: 0.0,
            fast_coeff: 0.0,
            slow_coeff: 0.0,
            release_coeff: 0.0,
            threshold_db,
        };
        det.configure(sample_rate, threshold_db, attack_ms, release_ms);
        det
    }

    fn configure(&mut self, sample_rate: f64, threshold_db: f64, attack_ms: f64, release_ms: f64) {
        let sr = max_f64(sample_rate, MIN_SAMPLE_RATE);
        let fast_tau = max_f64(attack_ms, 0.1) * 0.001 * sr;
        let slow_tau = max_f64(attack_ms * 12.0, 20.0) * 0.001 * sr;
        let rel_tau = max_f64(release_ms, 5.0) * 0.001 * sr;
        self.fast_coeff = exp_f64(-1.0 / fast_tau);
        self.slow_coeff = exp_f64(-1.0 / slow_tau);
        self.release_coeff = exp_f64(-1.0 / rel_tau);
        self.threshold_db = threshold_db;
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.activity = 0.0;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let level = abs_f64(sample);
        self.fast_env = self.fast_coeff * self.fast_env + (1.0 - self.fast_coeff) * level;
        self.slow_env = self.slow_coeff * self.slow_env + (1.0 - self.slow_coeff) * level;
        let ratio_db =
            linear_to_db(self.fast_env + LINEAR_FLOOR) - linear_to_db(self.slow_env + LINEAR_FLOOR);
        let raw = clamp_f64((ratio_db - self.threshold_db) / 12.0, 0.0, 1.0);
        if raw > self.activity {
            self.activity = raw;
        } else {
            self.activity = self.release_coeff * self.activity + (1.0 - self.release_coeff) * raw;
        }
        self.activity
    }
}

#[derive(Clone, Copy, Debug)]
struct FixedDelayLine {
    buffer: [f64; MAX_TAPS],
    write_pos: usize,
    delay_samples: usize,
}

impl FixedDelayLine {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffer: [0.0; MAX_TAPS],
            write_pos: 0,
            delay_samples: clamp_usize(delay_samples, 0, MAX_TAPS - 1),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = clamp_usize(delay_samples, 0, MAX_TAPS - 1);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_TAPS];
        self.write_pos = 0;
    }

    fn process(&mut self, input: f64) -> f64 {
        self.buffer[self.write_pos] = input;
        let read_pos = (self.write_pos + MAX_TAPS - self.delay_samples) % MAX_TAPS;
        let out = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % MAX_TAPS;
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChannelConvolver {
    ring: [f64; MAX_TAPS],
    write_pos: usize,
}

impl ChannelConvolver {
    pub fn new() -> Self {
        Self {
            ring: [0.0; MAX_TAPS],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; MAX_TAPS];
        self.write_pos = 0;
    }

    pub fn push_sample(&mut self, sample: f64) {
        self.ring[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % MAX_TAPS;
    }

    pub fn convolve_symmetric(&self, kernel: &FirKernel) -> f64 {
        let taps = kernel.tap_count;
        if taps == 0 || !kernel.initialized {
            return 0.0;
        }
        let latest = if self.write_pos == 0 {
            MAX_TAPS - 1
        } else {
            self.write_pos - 1
        };
        let center = taps / 2;
        let center_idx = (latest + MAX_TAPS - center) % MAX_TAPS;
        let mut acc = self.ring[center_idx] * kernel.coeffs[center];
        let mut k = 0usize;
        while k < center {
            let idx_front = (latest + MAX_TAPS - k) % MAX_TAPS;
            let idx_back = (latest + MAX_TAPS - (taps - 1 - k)) % MAX_TAPS;
            acc += (self.ring[idx_front] + self.ring[idx_back]) * kernel.coeffs[k];
            k += 1;
        }
        acc
    }

    pub fn process_sample(&mut self, input: f64, kernel: &FirKernel) -> f64 {
        self.push_sample(input);
        self.convolve_symmetric(kernel)
    }
}

impl Default for ChannelConvolver {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirEqTelemetry {
    pub active_slot: usize,
    pub crossfade_progress: f64,
    pub active_taps: usize,
    pub latency_samples: usize,
    pub latency_ms: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub pre_ringing_blend: f64,
    pub transient_activity: f64,
    pub nan_sanitized_count: u64,
    pub processed_frames: u64,
    pub kernel_checksum: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct LinearPhaseFirEqDsp {
    sample_rate: f64,
    kernels: [FirKernel; 2],
    active_slot: usize,
    crossfade_len: usize,
    crossfade_pos: usize,
    convolvers: [ChannelConvolver; MAX_CHANNELS],
    dry_delays: [FixedDelayLine; MAX_CHANNELS],
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_states: [[BiquadState; MAX_SLOPE_ORDER as usize]; MAX_CHANNELS],
    hp_states: [[BiquadState; MAX_SLOPE_ORDER as usize]; MAX_CHANNELS],
    detectors: [TransientDetector; MAX_CHANNELS],
    pre_ring_cfg: PreRingingControlConfig,
    wet_mix: f64,
    output_gain_lin: f64,
    bypass: bool,
    input_peak: f64,
    output_peak: f64,
    input_rms_sq: f64,
    output_rms_sq: f64,
    last_blend: f64,
    last_transient: f64,
    nan_sanitized_count: u64,
    processed_frames: u64,
}

impl LinearPhaseFirEqDsp {
    pub fn new(sample_rate: f64, tap_count: usize) -> Result<Self, FirEqError> {
        let kernel = FirKernel::design_delta(sample_rate, tap_count)?;
        let delay = (tap_count - 1) / 2;
        let pre_ring_cfg = PreRingingControlConfig::default_linear();
        let lp_coeffs = BiquadCoeffs::lowpass_butterworth(sample_rate, pre_ring_cfg.crossover_hz);
        let hp_coeffs = BiquadCoeffs::highpass_butterworth(sample_rate, pre_ring_cfg.crossover_hz);
        let det = TransientDetector::new(
            sample_rate,
            pre_ring_cfg.transient_threshold_db,
            pre_ring_cfg.transient_attack_ms,
            pre_ring_cfg.transient_release_ms,
        );
        Ok(Self {
            sample_rate,
            kernels: [kernel, kernel],
            active_slot: 0,
            crossfade_len: DEFAULT_CROSSFADE_SAMPLES,
            crossfade_pos: DEFAULT_CROSSFADE_SAMPLES,
            convolvers: [ChannelConvolver::new(); MAX_CHANNELS],
            dry_delays: [FixedDelayLine::new(delay), FixedDelayLine::new(delay)],
            lp_coeffs,
            hp_coeffs,
            lp_states: [[BiquadState::new(); MAX_SLOPE_ORDER as usize]; MAX_CHANNELS],
            hp_states: [[BiquadState::new(); MAX_SLOPE_ORDER as usize]; MAX_CHANNELS],
            detectors: [det, det],
            pre_ring_cfg,
            wet_mix: 1.0,
            output_gain_lin: 1.0,
            bypass: false,
            input_peak: 0.0,
            output_peak: 0.0,
            input_rms_sq: 0.0,
            output_rms_sq: 0.0,
            last_blend: 0.0,
            last_transient: 0.0,
            nan_sanitized_count: 0,
            processed_frames: 0,
        })
    }

    pub fn from_config(cfg: &EqBandDesignConfig) -> Result<Self, FirEqError> {
        let kernel = FirKernel::design_from_config(cfg)?;
        let mut dsp = Self::new(cfg.sample_rate, cfg.tap_count)?;
        dsp.kernels[0] = kernel;
        dsp.kernels[1] = kernel;
        Ok(dsp)
    }

    pub fn set_crossfade_samples(&mut self, samples: usize) -> Result<(), FirEqError> {
        if samples == 0 || samples > MAX_CROSSFADE_SAMPLES {
            return Err(FirEqError::InvalidCrossfadeSamples);
        }
        self.crossfade_len = samples;
        self.crossfade_pos = samples;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), FirEqError> {
        if !wet_mix.is_finite() {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&wet_mix) {
            return Err(FirEqError::InvalidBlendRatio);
        }
        self.wet_mix = wet_mix;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), FirEqError> {
        if !gain_db.is_finite() {
            return Err(FirEqError::NonFiniteParameter);
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
            return Err(FirEqError::InvalidGainDb);
        }
        self.output_gain_lin = db_to_linear(gain_db);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn set_pre_ringing_control(
        &mut self,
        cfg: PreRingingControlConfig,
    ) -> Result<(), FirEqError> {
        cfg.validate(self.sample_rate)?;
        self.pre_ring_cfg = cfg;
        self.lp_coeffs = BiquadCoeffs::lowpass_butterworth(self.sample_rate, cfg.crossover_hz);
        self.hp_coeffs = BiquadCoeffs::highpass_butterworth(self.sample_rate, cfg.crossover_hz);
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            self.detectors[ch].configure(
                self.sample_rate,
                cfg.transient_threshold_db,
                cfg.transient_attack_ms,
                cfg.transient_release_ms,
            );
            ch += 1;
        }
        Ok(())
    }

    pub fn apply_kernel_immediate(&mut self, kernel: FirKernel) -> Result<(), FirEqError> {
        if !kernel.is_initialized() {
            return Err(FirEqError::UninitializedKernel);
        }
        validate_tap_count(kernel.tap_count())?;
        self.kernels[0] = kernel;
        self.kernels[1] = kernel;
        self.active_slot = 0;
        self.crossfade_pos = self.crossfade_len;
        let delay = (kernel.tap_count() - 1) / 2;
        self.dry_delays[0].set_delay(delay);
        self.dry_delays[1].set_delay(delay);
        Ok(())
    }

    pub fn schedule_kernel_crossfade(&mut self, kernel: FirKernel) -> Result<(), FirEqError> {
        if !kernel.is_initialized() {
            return Err(FirEqError::UninitializedKernel);
        }
        validate_tap_count(kernel.tap_count())?;
        let next_slot = 1 - self.active_slot;
        self.kernels[next_slot] = kernel;
        self.active_slot = next_slot;
        self.crossfade_pos = 0;
        let delay = (kernel.tap_count() - 1) / 2;
        self.dry_delays[0].set_delay(delay);
        self.dry_delays[1].set_delay(delay);
        Ok(())
    }

    pub fn apply_config_crossfade(&mut self, cfg: &EqBandDesignConfig) -> Result<(), FirEqError> {
        let kernel = FirKernel::design_from_config(cfg)?;
        self.schedule_kernel_crossfade(kernel)
    }

    pub fn reset_state(&mut self) {
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            self.convolvers[ch].reset();
            self.dry_delays[ch].reset();
            self.detectors[ch].reset();
            let mut s = 0usize;
            while s < MAX_SLOPE_ORDER as usize {
                self.lp_states[ch][s].reset();
                self.hp_states[ch][s].reset();
                s += 1;
            }
            ch += 1;
        }
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.input_rms_sq = 0.0;
        self.output_rms_sq = 0.0;
        self.last_blend = 0.0;
        self.last_transient = 0.0;
    }

    pub fn reset_meters(&mut self) {
        self.input_peak = 0.0;
        self.output_peak = 0.0;
        self.input_rms_sq = 0.0;
        self.output_rms_sq = 0.0;
    }

    pub fn group_delay_report(&self) -> Result<GroupDelayReport, FirEqError> {
        self.kernels[self.active_slot].group_delay_report()
    }

    pub fn active_kernel(&self) -> &FirKernel {
        &self.kernels[self.active_slot]
    }

    fn process_channel_sample(&mut self, ch: usize, raw_input: f64, fade_alpha: f64) -> f64 {
        let (clean_in, was_bad) = sanitize_sample(raw_input);
        if was_bad {
            self.nan_sanitized_count += 1;
        }
        let abs_in = abs_f64(clean_in);
        if abs_in > self.input_peak {
            self.input_peak = abs_in;
        }
        self.input_rms_sq = 0.999 * self.input_rms_sq + 0.001 * (clean_in * clean_in);
        let delayed_dry = self.dry_delays[ch].process(clean_in);
        self.convolvers[ch].push_sample(clean_in);
        let cur_out = self.convolvers[ch].convolve_symmetric(&self.kernels[self.active_slot]);
        let fir_out = if fade_alpha < 1.0 {
            let prev_slot = 1 - self.active_slot;
            let prev_out = self.convolvers[ch].convolve_symmetric(&self.kernels[prev_slot]);
            prev_out + (cur_out - prev_out) * fade_alpha
        } else {
            cur_out
        };
        if self.bypass {
            self.output_rms_sq = 0.999 * self.output_rms_sq + 0.001 * (delayed_dry * delayed_dry);
            return delayed_dry;
        }
        let activity = self.detectors[ch].process(clean_in);
        self.last_transient = activity;
        let effective_blend = match self.pre_ring_cfg.mode {
            PhaseBlendMode::PureLinearPhase => 0.0,
            PhaseBlendMode::HybridLowFreqMinPhase => self.pre_ring_cfg.blend_ratio,
            PhaseBlendMode::AdaptiveTransientBlend => self.pre_ring_cfg.blend_ratio * activity,
        };
        self.last_blend = effective_blend;
        let mut blended_wet = fir_out;
        if effective_blend > EPSILON {
            let mut lp = delayed_dry;
            let mut hp = fir_out;
            let stages = self.pre_ring_cfg.slope_order as usize;
            let mut s = 0usize;
            while s < stages {
                lp = self.lp_states[ch][s].process(lp, &self.lp_coeffs);
                hp = self.hp_states[ch][s].process(hp, &self.hp_coeffs);
                s += 1;
            }
            let hybrid = lp + hp;
            blended_wet = fir_out + (hybrid - fir_out) * effective_blend;
        }
        let mixed = (delayed_dry * (1.0 - self.wet_mix) + blended_wet * self.wet_mix)
            * self.output_gain_lin;
        let (clean_out, out_bad) = sanitize_sample(mixed);
        if out_bad {
            self.nan_sanitized_count += 1;
        }
        let abs_out = abs_f64(clean_out);
        if abs_out > self.output_peak {
            self.output_peak = abs_out;
        }
        self.output_rms_sq = 0.999 * self.output_rms_sq + 0.001 * (clean_out * clean_out);
        clean_out
    }

    fn advance_crossfade(&mut self) -> f64 {
        if self.crossfade_pos < self.crossfade_len {
            self.crossfade_pos += 1;
            (self.crossfade_pos as f64) / (self.crossfade_len as f64)
        } else {
            1.0
        }
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let alpha = self.advance_crossfade();
        let out = self.process_channel_sample(0, input, alpha);
        self.processed_frames += 1;
        out
    }

    pub fn process_stereo_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let alpha = self.advance_crossfade();
        let out_l = self.process_channel_sample(0, left, alpha);
        let out_r = self.process_channel_sample(1, right, alpha);
        self.processed_frames += 1;
        (out_l, out_r)
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), FirEqError> {
        if input.is_empty() || input.len() != output.len() {
            return Err(FirEqError::InvalidBufferSize);
        }
        let mut i = 0usize;
        while i < input.len() {
            output[i] = self.process_mono_sample(input[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), FirEqError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(FirEqError::InvalidBufferSize);
        }
        let mut i = 0usize;
        while i < len {
            let (l, r) = self.process_stereo_frame(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> FirEqTelemetry {
        let active = &self.kernels[self.active_slot];
        let delay_samples = (active.tap_count() - 1) / 2;
        let latency_ms = (delay_samples as f64) * 1000.0 / self.sample_rate;
        let crossfade_progress = if self.crossfade_len == 0 {
            1.0
        } else {
            (self.crossfade_pos as f64) / (self.crossfade_len as f64)
        };
        FirEqTelemetry {
            active_slot: self.active_slot,
            crossfade_progress,
            active_taps: active.tap_count(),
            latency_samples: delay_samples,
            latency_ms,
            input_peak_db: linear_to_db(self.input_peak),
            output_peak_db: linear_to_db(self.output_peak),
            input_rms_db: linear_to_db(sqrt_f64(self.input_rms_sq)),
            output_rms_db: linear_to_db(sqrt_f64(self.output_rms_sq)),
            pre_ringing_blend: self.last_blend,
            transient_activity: self.last_transient,
            nan_sanitized_count: self.nan_sanitized_count,
            processed_frames: self.processed_frames,
            kernel_checksum: active.checksum_u64(),
        }
    }
}

pub fn build_mastering_sub_control_config(
    sample_rate: f64,
) -> Result<EqBandDesignConfig, FirEqError> {
    let mut cfg = EqBandDesignConfig::from_preset(sample_rate, QualityPreset::Mastering257)?;
    cfg.set_band(0, EqBandSpec::high_pass(28.0))?;
    cfg.set_band(1, EqBandSpec::peaking(120.0, -1.5, 2.0))?;
    cfg.set_band(2, EqBandSpec::high_shelf(8_000.0, 1.2, 0.8))?;
    Ok(cfg)
}

pub fn build_vocal_clean_config(sample_rate: f64) -> Result<EqBandDesignConfig, FirEqError> {
    let mut cfg = EqBandDesignConfig::from_preset(sample_rate, QualityPreset::Balanced129)?;
    cfg.set_band(0, EqBandSpec::high_pass(90.0))?;
    cfg.set_band(1, EqBandSpec::peaking(280.0, -2.5, 2.4))?;
    cfg.set_band(2, EqBandSpec::peaking(3_500.0, 1.8, 1.4))?;
    Ok(cfg)
}

#[cfg(test)]
mod tests;
