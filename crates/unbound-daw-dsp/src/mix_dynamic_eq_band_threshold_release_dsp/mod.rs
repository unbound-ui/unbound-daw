#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::fmt;

const MAX_BANDS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FREQ_HZ: f32 = 16.0;
const MAX_FREQ_NYQUIST_RATIO: f32 = 0.45;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 18.0;
const MIN_THRESHOLD_DB: f32 = -80.0;
const MAX_THRESHOLD_DB: f32 = 12.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 24.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_STATIC_GAIN_DB: f32 = -24.0;
const MAX_STATIC_GAIN_DB: f32 = 24.0;
const MIN_DYNAMIC_RANGE_DB: f32 = -24.0;
const MAX_DYNAMIC_RANGE_DB: f32 = 24.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 250.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 2_500.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 200.0;
const MIN_SMOOTH_MS: f32 = 0.5;
const MAX_SMOOTH_MS: f32 = 150.0;
const MIN_SIDECHAIN_Q: f32 = 0.2;
const MAX_SIDECHAIN_Q: f32 = 12.0;
const MIN_SIDECHAIN_OCTAVE_OFFSET: f32 = -4.0;
const MAX_SIDECHAIN_OCTAVE_OFFSET: f32 = 4.0;
const MIN_RMS_MS: f32 = 1.0;
const MAX_RMS_MS: f32 = 200.0;
const MIN_SLOW_RELEASE_FACTOR: f32 = 1.0;
const MAX_SLOW_RELEASE_FACTOR: f32 = 12.0;
const MIN_SLEW_DB_PER_MS: f32 = 0.05;
const MAX_SLEW_DB_PER_MS: f32 = 24.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_COUPLING_WEIGHT: f32 = -1.0;
const MAX_COUPLING_WEIGHT: f32 = 1.0;
const DENORMAL_FLOOR_F64: f64 = 1.0e-22;
const EPSILON_F64: f64 = 1.0e-15;
const SILENCE_DB_FLOOR: f64 = -120.0;
const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = 1.0 / core::f64::consts::LN_2;
const INV_LN10_F64: f64 = 1.0 / core::f64::consts::LN_10;
const SQRT_HALF_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;

const DEFAULT_BAND_FREQS_HZ: [f32; MAX_BANDS] = [
    55.0, 110.0, 250.0, 560.0, 1_250.0, 2_800.0, 6_300.0, 12_500.0,
];

const DEFAULT_BAND_QS: [f32; MAX_BANDS] = [0.707, 1.1, 1.2, 1.3, 1.4, 1.5, 1.3, 0.707];

#[inline]
fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn sanitize_f32(value: f32) -> (f32, bool) {
    if value.is_finite() {
        (value, false)
    } else {
        (0.0, true)
    }
}

#[inline]
fn flush_denormal_f64(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        value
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

fn round_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 0.0 {
        floor_f64(x + 0.5)
    } else {
        -floor_f64(-x + 0.5)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000_u64;
    let mut y = f64::from_bits(approx_bits);
    if !y.is_finite() || y <= 0.0 {
        y = x;
    }
    let mut i = 0;
    while i < 8 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= EPSILON_F64 * max_f64(1.0, abs_f64(next)) {
            y = next;
            break;
        }
        y = next;
        i += 1;
    }
    y
}

fn pow2_int_f64(k: i32) -> f64 {
    let clamped = if k < -1022 {
        -1022
    } else if k > 1023 {
        1023
    } else {
        k
    };
    let biased = (clamped + 1023) as u64;
    f64::from_bits(biased << 52)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = round_f64(clamped * INV_LN2_F64);
    let k = k_f as i32;
    let r = clamped - k_f * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let r7 = r6 * r;
    let r8 = r4 * r4;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5_040.0)
        + r8 * (1.0 / 40_320.0);
    poly * pow2_int_f64(k)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return SILENCE_DB_FLOOR * LN10_F64 / 20.0;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let frac_bits = bits & 0x000f_ffff_ffff_ffff_u64;
    let mut k = exp_bits - 1023;
    let mut m = f64::from_bits(frac_bits | 0x3ff0_0000_0000_0000_u64);
    if exp_bits == 0 {
        let mut normalized = x;
        let mut shift = 0;
        while normalized < 1.0 && shift < 1075 {
            normalized *= 2.0;
            shift += 1;
        }
        k = -shift;
        m = normalized;
    }
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 3;
    while n <= 23 {
        term *= t2;
        sum += term / (n as f64);
        n += 2;
    }
    (k as f64) * LN2_F64 + 2.0 * sum
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

fn db_to_linear_f64(db: f64) -> f64 {
    if db <= SILENCE_DB_FLOOR {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

fn linear_to_db_f64(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if mag <= 1.0e-6 {
        SILENCE_DB_FLOOR
    } else {
        max_f64(SILENCE_DB_FLOOR, 20.0 * ln_f64(mag) * INV_LN10_F64)
    }
}

fn wrap_pi_f64(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let k = round_f64(angle / TWO_PI_F64);
    angle - k * TWO_PI_F64
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_pi_f64(angle);
    let mut sign_cos = 1.0;
    if x > HALF_PI_F64 {
        x = PI_F64 - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI_F64 {
        x = -PI_F64 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0
                        - x2 * (1.0 / 362_880.0
                            - x2 * (1.0 / 39_916_800.0
                                - x2 * (1.0 / 6_227_020_800.0
                                    - x2 * (1.0 / 1_307_674_368_000.0))))))));
    let c = (1.0
        - x2 * (0.5
            - x2 * (1.0 / 24.0
                - x2 * (1.0 / 720.0
                    - x2 * (1.0 / 40_320.0
                        - x2 * (1.0 / 3_628_800.0
                            - x2 * (1.0 / 479_001_600.0 - x2 * (1.0 / 87_178_291_200.0))))))))
        * sign_cos;
    (s, c)
}

fn tan_f64(angle: f64) -> f64 {
    let clamped = clamp_f64(angle, -HALF_PI_F64 + 1.0e-6, HALF_PI_F64 - 1.0e-6);
    let (s, c) = sin_cos_f64(clamped);
    if abs_f64(c) < 1.0e-9 {
        if s >= 0.0 { 1.0e9 } else { -1.0e9 }
    } else {
        s / c
    }
}

fn tanh_soft_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -12.0, 12.0);
    let e2 = exp_f64(2.0 * clamped);
    (e2 - 1.0) / (e2 + 1.0)
}

fn time_ms_to_coeff_f64(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = max_f64(1.0, time_ms * 0.001 * sample_rate_hz);
    clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999_999)
}

fn ms_to_samples_f64(time_ms: f64, sample_rate_hz: f64) -> u32 {
    if !time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0;
    }
    let raw = time_ms * 0.001 * sample_rate_hz;
    if raw >= u32::MAX as f64 {
        u32::MAX
    } else {
        round_f64(raw) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    BandIndexOutOfRange,
    InvalidFrequency,
    InvalidQ,
    InvalidThreshold,
    InvalidKnee,
    InvalidRatio,
    InvalidStaticGain,
    InvalidDynamicRange,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidSmoothingMs,
    InvalidSidechainQ,
    InvalidSidechainOffset,
    InvalidRmsMs,
    InvalidSlowReleaseFactor,
    InvalidSlewRate,
    InvalidTrimGain,
    InvalidWetMix,
    InvalidCouplingWeight,
    InvalidCouplingStrength,
    InvalidFrameCount,
    NonFiniteInput,
}

impl DynamicEqError {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::BandIndexOutOfRange => "频段索引越界（必须位于 0 至 7）",
            Self::InvalidFrequency => "频段中心频率超出安全范围（16 Hz 至 0.45 倍采样率）",
            Self::InvalidQ => "频段品质因数 Q 超出允许范围（0.1 至 18.0）",
            Self::InvalidThreshold => "动态阈值超出允许范围（-80.0 dB 至 12.0 dB）",
            Self::InvalidKnee => "软拐点宽度超出允许范围（0.0 dB 至 24.0 dB）",
            Self::InvalidRatio => "压缩/扩展比率超出允许范围（1.0 至 20.0）",
            Self::InvalidStaticGain => "静态增益超出允许范围（-24.0 dB 至 24.0 dB）",
            Self::InvalidDynamicRange => "动态增益范围或限幅上下限配置无效",
            Self::InvalidAttackMs => "起振时间 Attack 超出允许范围（0.1 ms 至 250.0 ms）",
            Self::InvalidReleaseMs => "释放时间 Release 超出允许范围（5.0 ms 至 2500.0 ms）",
            Self::InvalidHoldMs => "保持时间 Hold 超出允许范围（0.0 ms 至 200.0 ms）",
            Self::InvalidSmoothingMs => "平滑时间常数超出允许范围（0.5 ms 至 150.0 ms）",
            Self::InvalidSidechainQ => "侧链检测滤波器 Q 值超出允许范围（0.2 至 12.0）",
            Self::InvalidSidechainOffset => "侧链频率八度偏移超出允许范围（-4.0 至 4.0）",
            Self::InvalidRmsMs => "侧链 RMS 积分窗口超出允许范围（1.0 ms 至 200.0 ms）",
            Self::InvalidSlowReleaseFactor => "双段自动释放慢速倍率超出允许范围（1.0 至 12.0）",
            Self::InvalidSlewRate => "增益变化最大斜率超出允许范围（0.05 至 24.0 dB/ms）",
            Self::InvalidTrimGain => "输入/输出或补偿增益超出允许范围（-24.0 dB 至 24.0 dB）",
            Self::InvalidWetMix => "干湿混合比例超出允许范围（0.0 至 1.0）",
            Self::InvalidCouplingWeight => "频段耦合权重超出允许范围（-1.0 至 1.0）",
            Self::InvalidCouplingStrength => "跨频段耦合总强度超出允许范围（0.0 至 1.0）",
            Self::InvalidFrameCount => "输入/输出音频缓冲长度不一致或为空",
            Self::NonFiniteInput => "检测到非有限浮点输入或参数（NaN/Inf）",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandFilterKind {
    Bell,
    LowShelf,
    HighShelf,
    Bypass,
}

impl BandFilterKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bell => "钟形均衡 (Bell)",
            Self::LowShelf => "低频搁架 (Low Shelf)",
            Self::HighShelf => "高频搁架 (High Shelf)",
            Self::Bypass => "直通 (Bypass)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    DownwardCompress,
    UpwardCompress,
    DownwardExpand,
    UpwardExpand,
    Bidirectional,
}

impl DynamicMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::DownwardCompress => "向下压缩",
            Self::UpwardCompress => "向上压缩",
            Self::DownwardExpand => "向下扩展",
            Self::UpwardExpand => "向上扩展",
            Self::Bidirectional => "双向压缩/扩展",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测 (RMS)",
            Self::Hybrid => "峰值/RMS 混合检测",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Linked,
    DualMono,
    MidSide,
}

impl StereoLinkMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linked => "立体声联动",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧 (M/S) 独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseCurveMode {
    Manual,
    AutoDualStage,
    ProgramDependent,
}

impl ReleaseCurveMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Manual => "手动单段释放",
            Self::AutoDualStage => "自动双段快/慢释放",
            Self::ProgramDependent => "节目相关自适应释放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandSidechainSource {
    Internal,
    External,
    LinkedMix,
}

impl BandSidechainSource {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Internal => "内部频段侧链",
            Self::External => "外部侧链",
            Self::LinkedMix => "内外部混合侧链",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandConfig {
    pub enabled: bool,
    pub solo_listen: bool,
    pub filter_kind: BandFilterKind,
    pub dynamic_mode: DynamicMode,
    pub detector_mode: DetectorMode,
    pub release_mode: ReleaseCurveMode,
    pub sidechain_source: BandSidechainSource,
    pub freq_hz: f32,
    pub q: f32,
    pub static_gain_db: f32,
    pub makeup_gain_db: f32,
    pub threshold_db: f32,
    pub knee_db: f32,
    pub ratio: f32,
    pub dynamic_range_db: f32,
    pub dynamic_lower_limit_db: f32,
    pub dynamic_upper_limit_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub auto_release_slow_factor: f32,
    pub sidechain_q: f32,
    pub sidechain_freq_offset_octaves: f32,
    pub detector_rms_ms: f32,
    pub gain_smooth_ms: f32,
    pub coeff_smooth_ms: f32,
    pub coupling_weight: f32,
}

impl DynamicEqBandConfig {
    pub fn default_for_index(index: usize) -> Self {
        let clamped_idx = if index < MAX_BANDS {
            index
        } else {
            MAX_BANDS - 1
        };
        let filter_kind = match clamped_idx {
            0 => BandFilterKind::LowShelf,
            idx if idx == MAX_BANDS - 1 => BandFilterKind::HighShelf,
            _ => BandFilterKind::Bell,
        };
        let threshold_db = match clamped_idx {
            0 => -20.0,
            1 => -22.0,
            2 => -24.0,
            3 => -23.0,
            4 => -22.0,
            5 => -20.0,
            6 => -21.0,
            _ => -18.0,
        };
        let release_ms = match clamped_idx {
            0 => 220.0,
            1 => 180.0,
            2 => 140.0,
            3 => 120.0,
            4 => 95.0,
            5 => 80.0,
            6 => 65.0,
            _ => 55.0,
        };
        let attack_ms = match clamped_idx {
            0 => 18.0,
            1 => 14.0,
            2 => 10.0,
            3 => 8.0,
            4 => 6.0,
            5 => 4.5,
            6 => 3.0,
            _ => 2.5,
        };
        Self {
            enabled: true,
            solo_listen: false,
            filter_kind,
            dynamic_mode: DynamicMode::DownwardCompress,
            detector_mode: DetectorMode::Hybrid,
            release_mode: ReleaseCurveMode::AutoDualStage,
            sidechain_source: BandSidechainSource::Internal,
            freq_hz: DEFAULT_BAND_FREQS_HZ[clamped_idx],
            q: DEFAULT_BAND_QS[clamped_idx],
            static_gain_db: 0.0,
            makeup_gain_db: 0.0,
            threshold_db,
            knee_db: 6.0,
            ratio: 3.0,
            dynamic_range_db: -6.0,
            dynamic_lower_limit_db: -12.0,
            dynamic_upper_limit_db: 12.0,
            attack_ms,
            release_ms,
            hold_ms: 8.0,
            auto_release_slow_factor: 4.0,
            sidechain_q: 1.4,
            sidechain_freq_offset_octaves: 0.0,
            detector_rms_ms: 15.0,
            gain_smooth_ms: 4.0,
            coeff_smooth_ms: 6.0,
            coupling_weight: 0.25,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), DynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let fields = [
            self.freq_hz,
            self.q,
            self.static_gain_db,
            self.makeup_gain_db,
            self.threshold_db,
            self.knee_db,
            self.ratio,
            self.dynamic_range_db,
            self.dynamic_lower_limit_db,
            self.dynamic_upper_limit_db,
            self.attack_ms,
            self.release_ms,
            self.hold_ms,
            self.auto_release_slow_factor,
            self.sidechain_q,
            self.sidechain_freq_offset_octaves,
            self.detector_rms_ms,
            self.gain_smooth_ms,
            self.coeff_smooth_ms,
            self.coupling_weight,
        ];
        for v in fields {
            if !v.is_finite() {
                return Err(DynamicEqError::NonFiniteInput);
            }
        }
        let max_freq = sample_rate_hz * MAX_FREQ_NYQUIST_RATIO;
        if self.freq_hz < MIN_FREQ_HZ || self.freq_hz > max_freq {
            return Err(DynamicEqError::InvalidFrequency);
        }
        if self.q < MIN_Q || self.q > MAX_Q {
            return Err(DynamicEqError::InvalidQ);
        }
        if self.static_gain_db < MIN_STATIC_GAIN_DB || self.static_gain_db > MAX_STATIC_GAIN_DB {
            return Err(DynamicEqError::InvalidStaticGain);
        }
        if self.makeup_gain_db < MIN_TRIM_DB || self.makeup_gain_db > MAX_TRIM_DB {
            return Err(DynamicEqError::InvalidTrimGain);
        }
        if self.threshold_db < MIN_THRESHOLD_DB || self.threshold_db > MAX_THRESHOLD_DB {
            return Err(DynamicEqError::InvalidThreshold);
        }
        if self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKnee);
        }
        if self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if self.dynamic_range_db < MIN_DYNAMIC_RANGE_DB
            || self.dynamic_range_db > MAX_DYNAMIC_RANGE_DB
        {
            return Err(DynamicEqError::InvalidDynamicRange);
        }
        if self.dynamic_lower_limit_db < MIN_DYNAMIC_RANGE_DB
            || self.dynamic_lower_limit_db > 0.0
            || self.dynamic_upper_limit_db < 0.0
            || self.dynamic_upper_limit_db > MAX_DYNAMIC_RANGE_DB
            || self.dynamic_lower_limit_db > self.dynamic_upper_limit_db
        {
            return Err(DynamicEqError::InvalidDynamicRange);
        }
        if self.attack_ms < MIN_ATTACK_MS || self.attack_ms > MAX_ATTACK_MS {
            return Err(DynamicEqError::InvalidAttackMs);
        }
        if self.release_ms < MIN_RELEASE_MS || self.release_ms > MAX_RELEASE_MS {
            return Err(DynamicEqError::InvalidReleaseMs);
        }
        if self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(DynamicEqError::InvalidHoldMs);
        }
        if self.auto_release_slow_factor < MIN_SLOW_RELEASE_FACTOR
            || self.auto_release_slow_factor > MAX_SLOW_RELEASE_FACTOR
        {
            return Err(DynamicEqError::InvalidSlowReleaseFactor);
        }
        if self.sidechain_q < MIN_SIDECHAIN_Q || self.sidechain_q > MAX_SIDECHAIN_Q {
            return Err(DynamicEqError::InvalidSidechainQ);
        }
        if self.sidechain_freq_offset_octaves < MIN_SIDECHAIN_OCTAVE_OFFSET
            || self.sidechain_freq_offset_octaves > MAX_SIDECHAIN_OCTAVE_OFFSET
        {
            return Err(DynamicEqError::InvalidSidechainOffset);
        }
        if self.detector_rms_ms < MIN_RMS_MS || self.detector_rms_ms > MAX_RMS_MS {
            return Err(DynamicEqError::InvalidRmsMs);
        }
        if self.gain_smooth_ms < MIN_SMOOTH_MS || self.gain_smooth_ms > MAX_SMOOTH_MS {
            return Err(DynamicEqError::InvalidSmoothingMs);
        }
        if self.coeff_smooth_ms < MIN_SMOOTH_MS || self.coeff_smooth_ms > MAX_SMOOTH_MS {
            return Err(DynamicEqError::InvalidSmoothingMs);
        }
        if self.coupling_weight < MIN_COUPLING_WEIGHT || self.coupling_weight > MAX_COUPLING_WEIGHT
        {
            return Err(DynamicEqError::InvalidCouplingWeight);
        }
        Ok(())
    }

    pub fn effective_sidechain_freq_hz(&self, sample_rate_hz: f32) -> f32 {
        let ratio = pow2_f64(self.sidechain_freq_offset_octaves as f64) as f32;
        let max_freq = sample_rate_hz * MAX_FREQ_NYQUIST_RATIO;
        clamp_f32(self.freq_hz * ratio, MIN_FREQ_HZ, max_freq)
    }
}

fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN2_F64)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqGlobalConfig {
    pub sample_rate_hz: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub global_bypass: bool,
    pub input_trim_db: f32,
    pub output_trim_db: f32,
    pub wet_mix: f32,
    pub max_slew_db_per_ms: f32,
    pub coupling_enabled: bool,
    pub coupling_strength: f32,
    pub soft_clip_guard: bool,
    pub soft_clip_ceiling_db: f32,
}

impl DynamicEqGlobalConfig {
    pub fn default_with_sample_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            stereo_link_mode: StereoLinkMode::Linked,
            global_bypass: false,
            input_trim_db: 0.0,
            output_trim_db: 0.0,
            wet_mix: 1.0,
            max_slew_db_per_ms: 4.5,
            coupling_enabled: true,
            coupling_strength: 0.2,
            soft_clip_guard: true,
            soft_clip_ceiling_db: -0.1,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.input_trim_db.is_finite()
            || !self.output_trim_db.is_finite()
            || !self.wet_mix.is_finite()
            || !self.max_slew_db_per_ms.is_finite()
            || !self.coupling_strength.is_finite()
            || !self.soft_clip_ceiling_db.is_finite()
        {
            return Err(DynamicEqError::NonFiniteInput);
        }
        if self.input_trim_db < MIN_TRIM_DB || self.input_trim_db > MAX_TRIM_DB {
            return Err(DynamicEqError::InvalidTrimGain);
        }
        if self.output_trim_db < MIN_TRIM_DB || self.output_trim_db > MAX_TRIM_DB {
            return Err(DynamicEqError::InvalidTrimGain);
        }
        if self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(DynamicEqError::InvalidWetMix);
        }
        if self.max_slew_db_per_ms < MIN_SLEW_DB_PER_MS
            || self.max_slew_db_per_ms > MAX_SLEW_DB_PER_MS
        {
            return Err(DynamicEqError::InvalidSlewRate);
        }
        if self.coupling_strength < 0.0 || self.coupling_strength > 1.0 {
            return Err(DynamicEqError::InvalidCouplingStrength);
        }
        if self.soft_clip_ceiling_db < MIN_TRIM_DB || self.soft_clip_ceiling_db > 6.0 {
            return Err(DynamicEqError::InvalidTrimGain);
        }
        Ok(())
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), DynamicEqError> {
    if !sample_rate_hz.is_finite() {
        return Err(DynamicEqError::NonFiniteInput);
    }
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(DynamicEqError::InvalidSampleRate);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfCoeffs {
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub m0: f64,
    pub m1: f64,
    pub m2: f64,
}

impl SvfCoeffs {
    pub fn bypass() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            m0: 1.0,
            m1: 0.0,
            m2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.a1.is_finite()
            && self.a2.is_finite()
            && self.a3.is_finite()
            && self.m0.is_finite()
            && self.m1.is_finite()
            && self.m2.is_finite()
    }
}

pub fn compute_svf_coeffs(
    kind: BandFilterKind,
    sample_rate_hz: f64,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
) -> SvfCoeffs {
    if matches!(kind, BandFilterKind::Bypass) || sample_rate_hz <= 0.0 {
        return SvfCoeffs::bypass();
    }
    let clamped_sr = clamp_f64(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ as f64,
        MAX_SAMPLE_RATE_HZ as f64,
    );
    let max_freq = clamped_sr * MAX_FREQ_NYQUIST_RATIO as f64;
    let safe_freq = clamp_f64(freq_hz, MIN_FREQ_HZ as f64, max_freq);
    let safe_q = clamp_f64(q, MIN_Q as f64, MAX_Q as f64);
    let safe_gain_db = clamp_f64(gain_db, -48.0, 48.0);
    let a = pow10_f64(safe_gain_db / 40.0);
    let g_base = tan_f64(PI_F64 * safe_freq / clamped_sr);

    match kind {
        BandFilterKind::Bypass => SvfCoeffs::bypass(),
        BandFilterKind::Bell => {
            if abs_f64(safe_gain_db) < 1.0e-5 {
                let g = g_base;
                let k = 1.0 / safe_q;
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                return SvfCoeffs {
                    a1,
                    a2,
                    a3,
                    m0: 1.0,
                    m1: 0.0,
                    m2: 0.0,
                };
            }
            let g = g_base;
            let k = 1.0 / (safe_q * max_f64(a, 1.0e-4));
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let m0 = 1.0;
            let m1 = k * (a * a - 1.0);
            let m2 = 0.0;
            SvfCoeffs {
                a1,
                a2,
                a3,
                m0,
                m1,
                m2,
            }
        }
        BandFilterKind::LowShelf => {
            let g = g_base / sqrt_f64(max_f64(a, 1.0e-4));
            let k = 1.0 / safe_q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let m0 = 1.0;
            let m1 = k * (a - 1.0);
            let m2 = a * a - 1.0;
            SvfCoeffs {
                a1,
                a2,
                a3,
                m0,
                m1,
                m2,
            }
        }
        BandFilterKind::HighShelf => {
            let g = g_base * sqrt_f64(max_f64(a, 1.0e-4));
            let k = 1.0 / safe_q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let m0 = a * a;
            let m1 = k * (1.0 - a) * a;
            let m2 = 1.0 - a * a;
            SvfCoeffs {
                a1,
                a2,
                a3,
                m0,
                m1,
                m2,
            }
        }
    }
}

fn compute_bandpass_svf_coeffs(sample_rate_hz: f64, freq_hz: f64, q: f64) -> SvfCoeffs {
    let clamped_sr = clamp_f64(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ as f64,
        MAX_SAMPLE_RATE_HZ as f64,
    );
    let max_freq = clamped_sr * MAX_FREQ_NYQUIST_RATIO as f64;
    let safe_freq = clamp_f64(freq_hz, MIN_FREQ_HZ as f64, max_freq);
    let safe_q = clamp_f64(q, MIN_SIDECHAIN_Q as f64, MAX_SIDECHAIN_Q as f64);
    let g = tan_f64(PI_F64 * safe_freq / clamped_sr);
    let k = 1.0 / safe_q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    SvfCoeffs {
        a1,
        a2,
        a3,
        m0: 0.0,
        m1: k,
        m2: 0.0,
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfState {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process_sample(&mut self, input: f64, coeffs: &SvfCoeffs) -> f64 {
        let v3 = input - self.ic2eq;
        let v1 = coeffs.a1 * self.ic1eq + coeffs.a2 * v3;
        let v2 = self.ic2eq + coeffs.a2 * self.ic1eq + coeffs.a3 * v3;
        self.ic1eq = flush_denormal_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal_f64(2.0 * v2 - self.ic2eq);
        let out = coeffs.m0 * input + coeffs.m1 * v1 + coeffs.m2 * v2;
        if out.is_finite() {
            flush_denormal_f64(out)
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothedSvfCoeffs {
    current: SvfCoeffs,
    smooth_coeff: f64,
}

impl SmoothedSvfCoeffs {
    fn new(initial: SvfCoeffs, smooth_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            smooth_coeff: time_ms_to_coeff_f64(smooth_ms, sample_rate_hz),
        }
    }

    fn set_time_ms(&mut self, smooth_ms: f64, sample_rate_hz: f64) {
        self.smooth_coeff = time_ms_to_coeff_f64(smooth_ms, sample_rate_hz);
    }

    fn snap_to(&mut self, target: SvfCoeffs) {
        self.current = if target.is_finite() {
            target
        } else {
            SvfCoeffs::bypass()
        };
    }

    #[inline]
    fn step_toward(&mut self, target: &SvfCoeffs) -> &SvfCoeffs {
        let alpha = 1.0 - self.smooth_coeff;
        let safe_target = if target.is_finite() {
            *target
        } else {
            self.current
        };
        self.current.a1 += alpha * (safe_target.a1 - self.current.a1);
        self.current.a2 += alpha * (safe_target.a2 - self.current.a2);
        self.current.a3 += alpha * (safe_target.a3 - self.current.a3);
        self.current.m0 += alpha * (safe_target.m0 - self.current.m0);
        self.current.m1 += alpha * (safe_target.m1 - self.current.m1);
        self.current.m2 += alpha * (safe_target.m2 - self.current.m2);
        if !self.current.is_finite() {
            self.current = SvfCoeffs::bypass();
        }
        &self.current
    }
}

pub fn estimate_max_coeff_step(prev: &SvfCoeffs, next: &SvfCoeffs) -> f64 {
    let mut max_delta = abs_f64(next.a1 - prev.a1);
    max_delta = max_f64(max_delta, abs_f64(next.a2 - prev.a2));
    max_delta = max_f64(max_delta, abs_f64(next.a3 - prev.a3));
    max_delta = max_f64(max_delta, abs_f64(next.m0 - prev.m0));
    max_delta = max_f64(max_delta, abs_f64(next.m1 - prev.m1));
    max_delta = max_f64(max_delta, abs_f64(next.m2 - prev.m2));
    max_delta
}

pub fn compute_svf_magnitude_db(
    kind: BandFilterKind,
    sample_rate_hz: f64,
    center_freq_hz: f64,
    q: f64,
    gain_db: f64,
    probe_freq_hz: f64,
) -> f64 {
    if matches!(kind, BandFilterKind::Bypass) || sample_rate_hz <= 0.0 || probe_freq_hz <= 0.0 {
        return 0.0;
    }
    let coeffs = compute_svf_coeffs(kind, sample_rate_hz, center_freq_hz, q, gain_db);
    let mut state = SvfState::new();
    let clamped_sr = clamp_f64(
        sample_rate_hz,
        MIN_SAMPLE_RATE_HZ as f64,
        MAX_SAMPLE_RATE_HZ as f64,
    );
    let step = TWO_PI_F64 * clamp_f64(probe_freq_hz, 1.0, clamped_sr * 0.49) / clamped_sr;
    let warmup = clamp_f64(clamped_sr * 0.06, 256.0, 4_096.0) as usize;
    let measure = clamp_f64(clamped_sr * 0.04, 256.0, 2_048.0) as usize;
    let mut phase = 0.0;
    let mut i = 0;
    while i < warmup {
        let (sp, _) = sin_cos_f64(phase);
        let _ = state.process_sample(sp, &coeffs);
        phase += step;
        if phase >= TWO_PI_F64 {
            phase -= TWO_PI_F64;
        }
        i += 1;
    }
    let mut in_sq = 0.0;
    let mut out_sq = 0.0;
    let mut j = 0;
    while j < measure {
        let (sp, _) = sin_cos_f64(phase);
        let y = state.process_sample(sp, &coeffs);
        in_sq += sp * sp;
        out_sq += y * y;
        phase += step;
        if phase >= TWO_PI_F64 {
            phase -= TWO_PI_F64;
        }
        j += 1;
    }
    if in_sq <= EPSILON_F64 {
        0.0
    } else {
        linear_to_db_f64(sqrt_f64(out_sq / in_sq))
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    value: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            value: initial,
            coeff: time_ms_to_coeff_f64(time_ms, sample_rate_hz),
        }
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate_hz: f64) {
        self.coeff = time_ms_to_coeff_f64(time_ms, sample_rate_hz);
    }

    fn reset(&mut self, value: f64) {
        self.value = if value.is_finite() { value } else { 0.0 };
    }

    #[inline]
    fn next(&mut self, target: f64) -> f64 {
        let safe_target = if target.is_finite() {
            target
        } else {
            self.value
        };
        self.value = safe_target + self.coeff * (self.value - safe_target);
        self.value = flush_denormal_f64(self.value);
        self.value
    }
}

#[derive(Debug, Clone, Copy)]
struct SlewLimitedGainSmoother {
    current_db: f64,
    smooth_coeff: f64,
    max_step_db: f64,
}

impl SlewLimitedGainSmoother {
    fn new(initial_db: f64, smooth_ms: f64, max_slew_db_per_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_sr = max_f64(MIN_SAMPLE_RATE_HZ as f64, sample_rate_hz);
        Self {
            current_db: initial_db,
            smooth_coeff: time_ms_to_coeff_f64(smooth_ms, safe_sr),
            max_step_db: max_f64(1.0e-5, max_slew_db_per_ms * 1000.0 / safe_sr),
        }
    }

    fn reconfigure(&mut self, smooth_ms: f64, max_slew_db_per_ms: f64, sample_rate_hz: f64) {
        let safe_sr = max_f64(MIN_SAMPLE_RATE_HZ as f64, sample_rate_hz);
        self.smooth_coeff = time_ms_to_coeff_f64(smooth_ms, safe_sr);
        self.max_step_db = max_f64(1.0e-5, max_slew_db_per_ms * 1000.0 / safe_sr);
    }

    fn reset(&mut self, value_db: f64) {
        self.current_db = if value_db.is_finite() { value_db } else { 0.0 };
    }

    #[inline]
    fn next(&mut self, target_db: f64) -> f64 {
        let safe_target = if target_db.is_finite() {
            clamp_f64(target_db, -48.0, 48.0)
        } else {
            self.current_db
        };
        let filtered = safe_target + self.smooth_coeff * (self.current_db - safe_target);
        let delta = clamp_f64(
            filtered - self.current_db,
            -self.max_step_db,
            self.max_step_db,
        );
        self.current_db = flush_denormal_f64(self.current_db + delta);
        self.current_db
    }
}

#[derive(Debug, Clone, Copy)]
struct BandEnvelopeDetector {
    peak_env: f64,
    rms_sq_env: f64,
    fast_env: f64,
    slow_env: f64,
    hold_counter: u32,
    hold_samples: u32,
    attack_coeff: f64,
    release_coeff: f64,
    slow_release_coeff: f64,
    rms_coeff: f64,
    last_effective_release_coeff: f64,
    sc_svf: SvfState,
    sc_coeffs: SvfCoeffs,
}

impl BandEnvelopeDetector {
    fn new(config: &DynamicEqBandConfig, sample_rate_hz: f64) -> Self {
        let sc_freq = config.effective_sidechain_freq_hz(sample_rate_hz as f32) as f64;
        let sc_coeffs =
            compute_bandpass_svf_coeffs(sample_rate_hz, sc_freq, config.sidechain_q as f64);
        let attack_coeff = time_ms_to_coeff_f64(config.attack_ms as f64, sample_rate_hz);
        let release_coeff = time_ms_to_coeff_f64(config.release_ms as f64, sample_rate_hz);
        let slow_release_coeff = time_ms_to_coeff_f64(
            config.release_ms as f64 * config.auto_release_slow_factor as f64,
            sample_rate_hz,
        );
        let rms_coeff = time_ms_to_coeff_f64(config.detector_rms_ms as f64, sample_rate_hz);
        let hold_samples = ms_to_samples_f64(config.hold_ms as f64, sample_rate_hz);
        Self {
            peak_env: 0.0,
            rms_sq_env: 0.0,
            fast_env: 0.0,
            slow_env: 0.0,
            hold_counter: 0,
            hold_samples,
            attack_coeff,
            release_coeff,
            slow_release_coeff,
            rms_coeff,
            last_effective_release_coeff: release_coeff,
            sc_svf: SvfState::new(),
            sc_coeffs,
        }
    }

    fn update_params(&mut self, config: &DynamicEqBandConfig, sample_rate_hz: f64) {
        let sc_freq = config.effective_sidechain_freq_hz(sample_rate_hz as f32) as f64;
        self.sc_coeffs =
            compute_bandpass_svf_coeffs(sample_rate_hz, sc_freq, config.sidechain_q as f64);
        self.attack_coeff = time_ms_to_coeff_f64(config.attack_ms as f64, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff_f64(config.release_ms as f64, sample_rate_hz);
        self.slow_release_coeff = time_ms_to_coeff_f64(
            config.release_ms as f64 * config.auto_release_slow_factor as f64,
            sample_rate_hz,
        );
        self.rms_coeff = time_ms_to_coeff_f64(config.detector_rms_ms as f64, sample_rate_hz);
        self.hold_samples = ms_to_samples_f64(config.hold_ms as f64, sample_rate_hz);
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
    }

    fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_sq_env = 0.0;
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.hold_counter = 0;
        self.last_effective_release_coeff = self.release_coeff;
        self.sc_svf.reset();
    }

    #[inline]
    fn filter_sidechain(&mut self, raw_sc: f64) -> f64 {
        self.sc_svf.process_sample(raw_sc, &self.sc_coeffs)
    }

    #[inline]
    fn update_from_abs(
        &mut self,
        abs_level: f64,
        detector_mode: DetectorMode,
        release_mode: ReleaseCurveMode,
    ) -> f64 {
        let level = if abs_level.is_finite() {
            max_f64(0.0, abs_level)
        } else {
            0.0
        };
        let sq = level * level;
        self.rms_sq_env = flush_denormal_f64(sq + self.rms_coeff * (self.rms_sq_env - sq));
        let rms_val = sqrt_f64(max_f64(0.0, self.rms_sq_env));

        let target = match detector_mode {
            DetectorMode::Peak => level,
            DetectorMode::Rms => rms_val,
            DetectorMode::Hybrid => 0.55 * level + 0.45 * rms_val,
        };

        if target >= self.fast_env {
            self.fast_env = target + self.attack_coeff * (self.fast_env - target);
        } else {
            self.fast_env = target + self.release_coeff * (self.fast_env - target);
        }
        if target >= self.slow_env {
            self.slow_env = target + self.attack_coeff * (self.slow_env - target);
        } else {
            self.slow_env = target + self.slow_release_coeff * (self.slow_env - target);
        }
        self.fast_env = flush_denormal_f64(self.fast_env);
        self.slow_env = flush_denormal_f64(self.slow_env);

        let effective_release = match release_mode {
            ReleaseCurveMode::Manual => self.release_coeff,
            ReleaseCurveMode::AutoDualStage => {
                let sustain_ratio = if self.fast_env > 1.0e-6 {
                    clamp_f64(self.slow_env / self.fast_env, 0.0, 1.0)
                } else {
                    0.0
                };
                self.release_coeff + sustain_ratio * (self.slow_release_coeff - self.release_coeff)
            }
            ReleaseCurveMode::ProgramDependent => {
                let crest = if rms_val > 1.0e-6 {
                    clamp_f64(level / rms_val, 1.0, 6.0)
                } else {
                    1.0
                };
                let transient_weight = (crest - 1.0) / 5.0;
                self.slow_release_coeff
                    + transient_weight * (self.release_coeff - self.slow_release_coeff)
            }
        };
        self.last_effective_release_coeff = clamp_f64(effective_release, 0.0, 0.999_999);

        if target >= self.peak_env {
            self.peak_env = target + self.attack_coeff * (self.peak_env - target);
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.peak_env = target + self.last_effective_release_coeff * (self.peak_env - target);
        }
        self.peak_env = flush_denormal_f64(self.peak_env);
        self.peak_env
    }
}

pub fn compute_band_dynamic_gain_db(config: &DynamicEqBandConfig, detector_level_db: f64) -> f64 {
    if !config.enabled || matches!(config.filter_kind, BandFilterKind::Bypass) {
        return 0.0;
    }
    let level_db = if detector_level_db.is_finite() {
        clamp_f64(detector_level_db, SILENCE_DB_FLOOR, 24.0)
    } else {
        SILENCE_DB_FLOOR
    };
    let threshold = config.threshold_db as f64;
    let knee = max_f64(0.0, config.knee_db as f64);
    let half_knee = knee * 0.5;
    let ratio = clamp_f64(config.ratio as f64, MIN_RATIO as f64, MAX_RATIO as f64);
    let diff = level_db - threshold;

    let slope_compress = 1.0 - 1.0 / ratio;
    let slope_expand = ratio - 1.0;

    let raw_gain_db = match config.dynamic_mode {
        DynamicMode::DownwardCompress => {
            if knee > 0.0 && diff > -half_knee && diff < half_knee {
                let x = diff + half_knee;
                -slope_compress * (x * x) / (2.0 * knee)
            } else if diff >= half_knee {
                -slope_compress * diff
            } else {
                0.0
            }
        }
        DynamicMode::UpwardCompress => {
            if knee > 0.0 && diff > -half_knee && diff < half_knee {
                let x = half_knee - diff;
                slope_compress * (x * x) / (2.0 * knee)
            } else if diff <= -half_knee {
                slope_compress * (-diff)
            } else {
                0.0
            }
        }
        DynamicMode::DownwardExpand => {
            if knee > 0.0 && diff > -half_knee && diff < half_knee {
                let x = half_knee - diff;
                -slope_expand * (x * x) / (2.0 * knee)
            } else if diff <= -half_knee {
                -slope_expand * (-diff)
            } else {
                0.0
            }
        }
        DynamicMode::UpwardExpand => {
            if knee > 0.0 && diff > -half_knee && diff < half_knee {
                let x = diff + half_knee;
                slope_expand * (x * x) / (2.0 * knee)
            } else if diff >= half_knee {
                slope_expand * diff
            } else {
                0.0
            }
        }
        DynamicMode::Bidirectional => {
            if diff > 0.0 {
                let x = if knee > 0.0 && diff < half_knee {
                    (diff + half_knee) * (diff + half_knee) / (2.0 * knee)
                } else {
                    diff
                };
                -slope_compress * x
            } else {
                let below = -diff;
                let x = if knee > 0.0 && below < half_knee {
                    (below + half_knee) * (below + half_knee) / (2.0 * knee)
                } else {
                    below
                };
                slope_compress * x
            }
        }
    };

    let range_limit = config.dynamic_range_db as f64;
    let range_clamped = if range_limit < 0.0 {
        clamp_f64(raw_gain_db, range_limit, 0.0)
    } else if range_limit > 0.0 {
        clamp_f64(raw_gain_db, 0.0, range_limit)
    } else {
        0.0
    };

    let bounded = match config.dynamic_mode {
        DynamicMode::Bidirectional => {
            let max_mag = abs_f64(range_limit);
            clamp_f64(raw_gain_db, -max_mag, max_mag)
        }
        _ => range_clamped,
    };

    clamp_f64(
        bounded,
        config.dynamic_lower_limit_db as f64,
        config.dynamic_upper_limit_db as f64,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DynamicEqBandTelemetry {
    pub detector_level_db: f32,
    pub raw_dynamic_gain_db: f32,
    pub coupled_offset_db: f32,
    pub smoothed_dynamic_gain_db: f32,
    pub total_gain_db: f32,
    pub envelope_peak: f32,
    pub effective_release_coeff: f32,
    pub hold_active: bool,
    pub range_limited: bool,
}

#[derive(Debug, Clone, Copy)]
struct DynamicEqBandProcessor {
    config: DynamicEqBandConfig,
    sample_rate_hz: f64,
    svf_l: SvfState,
    svf_r: SvfState,
    det_l: BandEnvelopeDetector,
    det_r: BandEnvelopeDetector,
    gain_smoother_l: SlewLimitedGainSmoother,
    gain_smoother_r: SlewLimitedGainSmoother,
    coeff_smoother_l: SmoothedSvfCoeffs,
    coeff_smoother_r: SmoothedSvfCoeffs,
    freq_smoother: OnePoleSmoother,
    q_smoother: OnePoleSmoother,
    static_gain_smoother: OnePoleSmoother,
    last_dynamic_gain_l: f64,
    last_dynamic_gain_r: f64,
    telemetry: DynamicEqBandTelemetry,
}

impl DynamicEqBandProcessor {
    fn new(config: DynamicEqBandConfig, sample_rate_hz: f64, max_slew_db_per_ms: f64) -> Self {
        let initial_coeffs = compute_svf_coeffs(
            config.filter_kind,
            sample_rate_hz,
            config.freq_hz as f64,
            config.q as f64,
            config.static_gain_db as f64,
        );
        Self {
            svf_l: SvfState::new(),
            svf_r: SvfState::new(),
            det_l: BandEnvelopeDetector::new(&config, sample_rate_hz),
            det_r: BandEnvelopeDetector::new(&config, sample_rate_hz),
            gain_smoother_l: SlewLimitedGainSmoother::new(
                0.0,
                config.gain_smooth_ms as f64,
                max_slew_db_per_ms,
                sample_rate_hz,
            ),
            gain_smoother_r: SlewLimitedGainSmoother::new(
                0.0,
                config.gain_smooth_ms as f64,
                max_slew_db_per_ms,
                sample_rate_hz,
            ),
            coeff_smoother_l: SmoothedSvfCoeffs::new(
                initial_coeffs,
                config.coeff_smooth_ms as f64,
                sample_rate_hz,
            ),
            coeff_smoother_r: SmoothedSvfCoeffs::new(
                initial_coeffs,
                config.coeff_smooth_ms as f64,
                sample_rate_hz,
            ),
            freq_smoother: OnePoleSmoother::new(
                config.freq_hz as f64,
                config.coeff_smooth_ms as f64,
                sample_rate_hz,
            ),
            q_smoother: OnePoleSmoother::new(
                config.q as f64,
                config.coeff_smooth_ms as f64,
                sample_rate_hz,
            ),
            static_gain_smoother: OnePoleSmoother::new(
                config.static_gain_db as f64,
                config.gain_smooth_ms as f64,
                sample_rate_hz,
            ),
            last_dynamic_gain_l: 0.0,
            last_dynamic_gain_r: 0.0,
            telemetry: DynamicEqBandTelemetry {
                detector_level_db: SILENCE_DB_FLOOR as f32,
                ..DynamicEqBandTelemetry::default()
            },
            config,
            sample_rate_hz,
        }
    }

    fn set_config(&mut self, config: DynamicEqBandConfig, max_slew_db_per_ms: f64) {
        self.config = config;
        self.det_l.update_params(&self.config, self.sample_rate_hz);
        self.det_r.update_params(&self.config, self.sample_rate_hz);
        self.gain_smoother_l.reconfigure(
            self.config.gain_smooth_ms as f64,
            max_slew_db_per_ms,
            self.sample_rate_hz,
        );
        self.gain_smoother_r.reconfigure(
            self.config.gain_smooth_ms as f64,
            max_slew_db_per_ms,
            self.sample_rate_hz,
        );
        self.coeff_smoother_l
            .set_time_ms(self.config.coeff_smooth_ms as f64, self.sample_rate_hz);
        self.coeff_smoother_r
            .set_time_ms(self.config.coeff_smooth_ms as f64, self.sample_rate_hz);
        self.freq_smoother
            .set_time_ms(self.config.coeff_smooth_ms as f64, self.sample_rate_hz);
        self.q_smoother
            .set_time_ms(self.config.coeff_smooth_ms as f64, self.sample_rate_hz);
        self.static_gain_smoother
            .set_time_ms(self.config.gain_smooth_ms as f64, self.sample_rate_hz);
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64, max_slew_db_per_ms: f64) {
        self.sample_rate_hz = sample_rate_hz;
        let cfg = self.config;
        self.set_config(cfg, max_slew_db_per_ms);
        self.reset();
    }

    fn reset(&mut self) {
        self.svf_l.reset();
        self.svf_r.reset();
        self.det_l.reset();
        self.det_r.reset();
        self.gain_smoother_l.reset(0.0);
        self.gain_smoother_r.reset(0.0);
        self.freq_smoother.reset(self.config.freq_hz as f64);
        self.q_smoother.reset(self.config.q as f64);
        self.static_gain_smoother
            .reset(self.config.static_gain_db as f64);
        let init_coeffs = compute_svf_coeffs(
            self.config.filter_kind,
            self.sample_rate_hz,
            self.config.freq_hz as f64,
            self.config.q as f64,
            self.config.static_gain_db as f64,
        );
        self.coeff_smoother_l.snap_to(init_coeffs);
        self.coeff_smoother_r.snap_to(init_coeffs);
        self.last_dynamic_gain_l = 0.0;
        self.last_dynamic_gain_r = 0.0;
        self.telemetry = DynamicEqBandTelemetry {
            detector_level_db: SILENCE_DB_FLOOR as f32,
            ..DynamicEqBandTelemetry::default()
        };
    }

    #[inline]
    fn detect_sidechain(
        &mut self,
        sc_in_l: f64,
        sc_in_r: f64,
        ext_sc_l: f64,
        ext_sc_r: f64,
        link_mode: StereoLinkMode,
    ) -> (f64, f64, f64, f64) {
        let (src_l, src_r) = match self.config.sidechain_source {
            BandSidechainSource::Internal => (sc_in_l, sc_in_r),
            BandSidechainSource::External => (ext_sc_l, ext_sc_r),
            BandSidechainSource::LinkedMix => {
                (0.5 * (sc_in_l + ext_sc_l), 0.5 * (sc_in_r + ext_sc_r))
            }
        };
        let bp_l = self.det_l.filter_sidechain(src_l);
        let bp_r = self.det_r.filter_sidechain(src_r);
        let (raw_gain_l, raw_gain_r, det_db) = match link_mode {
            StereoLinkMode::Linked => {
                let linked_abs = max_f64(abs_f64(bp_l), abs_f64(bp_r));
                let env_l = self.det_l.update_from_abs(
                    linked_abs,
                    self.config.detector_mode,
                    self.config.release_mode,
                );
                let _ = self.det_r.update_from_abs(
                    linked_abs,
                    self.config.detector_mode,
                    self.config.release_mode,
                );
                let db = linear_to_db_f64(env_l);
                let g = compute_band_dynamic_gain_db(&self.config, db);
                (g, g, db)
            }
            StereoLinkMode::DualMono | StereoLinkMode::MidSide => {
                let env_l = self.det_l.update_from_abs(
                    abs_f64(bp_l),
                    self.config.detector_mode,
                    self.config.release_mode,
                );
                let env_r = self.det_r.update_from_abs(
                    abs_f64(bp_r),
                    self.config.detector_mode,
                    self.config.release_mode,
                );
                let db_l = linear_to_db_f64(env_l);
                let db_r = linear_to_db_f64(env_r);
                let g_l = compute_band_dynamic_gain_db(&self.config, db_l);
                let g_r = compute_band_dynamic_gain_db(&self.config, db_r);
                (g_l, g_r, max_f64(db_l, db_r))
            }
        };
        self.last_dynamic_gain_l = raw_gain_l;
        self.last_dynamic_gain_r = raw_gain_r;
        (raw_gain_l, raw_gain_r, det_db, 0.5 * (bp_l + bp_r))
    }

    #[inline]
    fn process_audio_coupled(
        &mut self,
        in_l: f64,
        in_r: f64,
        raw_gain_l: f64,
        raw_gain_r: f64,
        det_db: f64,
        coupled_offset_l: f64,
        coupled_offset_r: f64,
    ) -> (f64, f64) {
        let lower = self.config.dynamic_lower_limit_db as f64;
        let upper = self.config.dynamic_upper_limit_db as f64;
        let target_dyn_l = clamp_f64(raw_gain_l + coupled_offset_l, lower, upper);
        let target_dyn_r = clamp_f64(raw_gain_r + coupled_offset_r, lower, upper);
        let smooth_dyn_l = self.gain_smoother_l.next(if self.config.enabled {
            target_dyn_l
        } else {
            0.0
        });
        let smooth_dyn_r = self.gain_smoother_r.next(if self.config.enabled {
            target_dyn_r
        } else {
            0.0
        });
        let smooth_freq = self.freq_smoother.next(self.config.freq_hz as f64);
        let smooth_q = self.q_smoother.next(self.config.q as f64);
        let smooth_static = self.static_gain_smoother.next(if self.config.enabled {
            self.config.static_gain_db as f64
        } else {
            0.0
        });
        let makeup = if self.config.enabled {
            self.config.makeup_gain_db as f64
        } else {
            0.0
        };
        let total_l_db = smooth_static + smooth_dyn_l + makeup;
        let total_r_db = smooth_static + smooth_dyn_r + makeup;

        let target_coeffs_l = if self.config.enabled {
            compute_svf_coeffs(
                self.config.filter_kind,
                self.sample_rate_hz,
                smooth_freq,
                smooth_q,
                total_l_db,
            )
        } else {
            SvfCoeffs::bypass()
        };
        let target_coeffs_r = if self.config.enabled {
            compute_svf_coeffs(
                self.config.filter_kind,
                self.sample_rate_hz,
                smooth_freq,
                smooth_q,
                total_r_db,
            )
        } else {
            SvfCoeffs::bypass()
        };
        let c_l = self.coeff_smoother_l.step_toward(&target_coeffs_l);
        let c_r = self.coeff_smoother_r.step_toward(&target_coeffs_r);
        let out_l = self.svf_l.process_sample(in_l, c_l);
        let out_r = self.svf_r.process_sample(in_r, c_r);

        let avg_raw = 0.5 * (raw_gain_l + raw_gain_r);
        let avg_smooth = 0.5 * (smooth_dyn_l + smooth_dyn_r);
        let avg_total = 0.5 * (total_l_db + total_r_db);
        let range_abs = abs_f64(self.config.dynamic_range_db as f64);
        let range_limited = abs_f64(avg_raw) >= max_f64(0.0, range_abs - 1.0e-3) && range_abs > 0.0;
        self.telemetry = DynamicEqBandTelemetry {
            detector_level_db: det_db as f32,
            raw_dynamic_gain_db: avg_raw as f32,
            coupled_offset_db: (0.5 * (coupled_offset_l + coupled_offset_r)) as f32,
            smoothed_dynamic_gain_db: avg_smooth as f32,
            total_gain_db: avg_total as f32,
            envelope_peak: max_f64(self.det_l.peak_env, self.det_r.peak_env) as f32,
            effective_release_coeff: self.det_l.last_effective_release_coeff as f32,
            hold_active: self.det_l.hold_counter > 0 || self.det_r.hold_counter > 0,
            range_limited,
        };
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DynamicEqTelemetry {
    pub bands: [DynamicEqBandTelemetry; MAX_BANDS],
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
    pub input_rms_db: f32,
    pub output_rms_db: f32,
    pub max_abs_dynamic_gain_db: f32,
    pub active_band_count: u8,
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone)]
pub struct MultibandDynamicEqDsp {
    global: DynamicEqGlobalConfig,
    bands: [DynamicEqBandProcessor; MAX_BANDS],
    input_trim_lin: f64,
    output_trim_lin: f64,
    soft_clip_ceiling_lin: f64,
    in_rms_sq: f64,
    out_rms_sq: f64,
    rms_meter_coeff: f64,
    telemetry: DynamicEqTelemetry,
}

impl MultibandDynamicEqDsp {
    pub fn new(global: DynamicEqGlobalConfig) -> Result<Self, DynamicEqError> {
        global.validate()?;
        let sr = global.sample_rate_hz as f64;
        let max_slew = global.max_slew_db_per_ms as f64;
        let bands = [
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(0), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(1), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(2), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(3), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(4), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(5), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(6), sr, max_slew),
            DynamicEqBandProcessor::new(DynamicEqBandConfig::default_for_index(7), sr, max_slew),
        ];
        Ok(Self {
            global,
            bands,
            input_trim_lin: db_to_linear_f64(global.input_trim_db as f64),
            output_trim_lin: db_to_linear_f64(global.output_trim_db as f64),
            soft_clip_ceiling_lin: db_to_linear_f64(global.soft_clip_ceiling_db as f64),
            in_rms_sq: 0.0,
            out_rms_sq: 0.0,
            rms_meter_coeff: time_ms_to_coeff_f64(50.0, sr),
            telemetry: DynamicEqTelemetry {
                input_rms_db: SILENCE_DB_FLOOR as f32,
                output_rms_db: SILENCE_DB_FLOOR as f32,
                active_band_count: MAX_BANDS as u8,
                ..DynamicEqTelemetry::default()
            },
        })
    }

    pub fn default_mastering(sample_rate_hz: f32) -> Result<Self, DynamicEqError> {
        Self::new(DynamicEqGlobalConfig::default_with_sample_rate(
            sample_rate_hz,
        ))
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_BANDS {
            self.bands[i].reset();
            i += 1;
        }
        self.in_rms_sq = 0.0;
        self.out_rms_sq = 0.0;
        self.telemetry = DynamicEqTelemetry {
            input_rms_db: SILENCE_DB_FLOOR as f32,
            output_rms_db: SILENCE_DB_FLOOR as f32,
            active_band_count: self.count_active_bands(),
            ..DynamicEqTelemetry::default()
        };
    }

    pub fn band_count(&self) -> usize {
        MAX_BANDS
    }

    pub fn global_config(&self) -> DynamicEqGlobalConfig {
        self.global
    }

    pub fn set_global_config(
        &mut self,
        global: DynamicEqGlobalConfig,
    ) -> Result<(), DynamicEqError> {
        global.validate()?;
        let sr_changed = abs_f32(global.sample_rate_hz - self.global.sample_rate_hz) > 1.0e-3;
        let slew_changed =
            abs_f32(global.max_slew_db_per_ms - self.global.max_slew_db_per_ms) > 1.0e-4;
        self.global = global;
        self.input_trim_lin = db_to_linear_f64(global.input_trim_db as f64);
        self.output_trim_lin = db_to_linear_f64(global.output_trim_db as f64);
        self.soft_clip_ceiling_lin = db_to_linear_f64(global.soft_clip_ceiling_db as f64);
        let sr = global.sample_rate_hz as f64;
        if sr_changed {
            self.rms_meter_coeff = time_ms_to_coeff_f64(50.0, sr);
            let mut i = 0;
            while i < MAX_BANDS {
                self.bands[i].set_sample_rate(sr, global.max_slew_db_per_ms as f64);
                i += 1;
            }
        } else if slew_changed {
            let mut i = 0;
            while i < MAX_BANDS {
                let cfg = self.bands[i].config;
                self.bands[i].set_config(cfg, global.max_slew_db_per_ms as f64);
                i += 1;
            }
        }
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), DynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut next = self.global;
        next.sample_rate_hz = sample_rate_hz;
        self.set_global_config(next)
    }

    pub fn get_band_config(
        &self,
        band_index: usize,
    ) -> Result<DynamicEqBandConfig, DynamicEqError> {
        if band_index >= MAX_BANDS {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        Ok(self.bands[band_index].config)
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        config: DynamicEqBandConfig,
    ) -> Result<(), DynamicEqError> {
        if band_index >= MAX_BANDS {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        config.validate(self.global.sample_rate_hz)?;
        self.bands[band_index].set_config(config, self.global.max_slew_db_per_ms as f64);
        self.telemetry.active_band_count = self.count_active_bands();
        Ok(())
    }

    pub fn set_band_enabled(
        &mut self,
        band_index: usize,
        enabled: bool,
    ) -> Result<(), DynamicEqError> {
        let mut cfg = self.get_band_config(band_index)?;
        cfg.enabled = enabled;
        self.set_band_config(band_index, cfg)
    }

    pub fn set_band_threshold_db(
        &mut self,
        band_index: usize,
        threshold_db: f32,
    ) -> Result<(), DynamicEqError> {
        let mut cfg = self.get_band_config(band_index)?;
        cfg.threshold_db = threshold_db;
        self.set_band_config(band_index, cfg)
    }

    pub fn set_band_release_ms(
        &mut self,
        band_index: usize,
        release_ms: f32,
    ) -> Result<(), DynamicEqError> {
        let mut cfg = self.get_band_config(band_index)?;
        cfg.release_ms = release_ms;
        self.set_band_config(band_index, cfg)
    }

    pub fn set_band_dynamic_range_db(
        &mut self,
        band_index: usize,
        range_db: f32,
    ) -> Result<(), DynamicEqError> {
        let mut cfg = self.get_band_config(band_index)?;
        cfg.dynamic_range_db = range_db;
        self.set_band_config(band_index, cfg)
    }

    pub fn set_band_coupling_weight(
        &mut self,
        band_index: usize,
        weight: f32,
    ) -> Result<(), DynamicEqError> {
        let mut cfg = self.get_band_config(band_index)?;
        cfg.coupling_weight = weight;
        self.set_band_config(band_index, cfg)
    }

    pub fn telemetry(&self) -> &DynamicEqTelemetry {
        &self.telemetry
    }

    fn count_active_bands(&self) -> u8 {
        let mut count = 0u8;
        let mut i = 0;
        while i < MAX_BANDS {
            if self.bands[i].config.enabled
                && !matches!(self.bands[i].config.filter_kind, BandFilterKind::Bypass)
            {
                count += 1;
            }
            i += 1;
        }
        count
    }

    #[inline]
    fn apply_soft_clip_guard(&self, sample: f64) -> f64 {
        if !self.global.soft_clip_guard {
            return sample;
        }
        let ceiling = max_f64(0.05, self.soft_clip_ceiling_lin);
        let knee_start = ceiling * 0.85;
        let mag = abs_f64(sample);
        if mag <= knee_start {
            return sample;
        }
        let headroom = max_f64(1.0e-5, ceiling - knee_start);
        let shaped = knee_start + headroom * tanh_soft_f64((mag - knee_start) / headroom);
        if sample < 0.0 { -shaped } else { shaped }
    }

    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        self.process_frame_with_sidechain(in_l, in_r, in_l, in_r)
    }

    pub fn process_frame_with_sidechain(
        &mut self,
        in_l: f32,
        in_r: f32,
        sc_l: f32,
        sc_r: f32,
    ) -> (f32, f32) {
        let (clean_in_l, nf1) = sanitize_f32(in_l);
        let (clean_in_r, nf2) = sanitize_f32(in_r);
        let (clean_sc_l, nf3) = sanitize_f32(sc_l);
        let (clean_sc_r, nf4) = sanitize_f32(sc_r);
        if nf1 || nf2 || nf3 || nf4 {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }

        let dry_l = clean_in_l as f64;
        let dry_r = clean_in_r as f64;
        let in_energy = 0.5 * (dry_l * dry_l + dry_r * dry_r);
        self.in_rms_sq =
            flush_denormal_f64(in_energy + self.rms_meter_coeff * (self.in_rms_sq - in_energy));
        self.telemetry.input_peak_l = max_f32(self.telemetry.input_peak_l, abs_f32(clean_in_l));
        self.telemetry.input_peak_r = max_f32(self.telemetry.input_peak_r, abs_f32(clean_in_r));

        if self.global.global_bypass {
            let out_energy = in_energy;
            self.out_rms_sq = flush_denormal_f64(
                out_energy + self.rms_meter_coeff * (self.out_rms_sq - out_energy),
            );
            self.telemetry.input_rms_db = linear_to_db_f64(sqrt_f64(self.in_rms_sq)) as f32;
            self.telemetry.output_rms_db = linear_to_db_f64(sqrt_f64(self.out_rms_sq)) as f32;
            self.telemetry.output_peak_l =
                max_f32(self.telemetry.output_peak_l, abs_f32(clean_in_l));
            self.telemetry.output_peak_r =
                max_f32(self.telemetry.output_peak_r, abs_f32(clean_in_r));
            return (clean_in_l, clean_in_r);
        }

        let trimmed_l = dry_l * self.input_trim_lin;
        let trimmed_r = dry_r * self.input_trim_lin;
        let ext_l = clean_sc_l as f64 * self.input_trim_lin;
        let ext_r = clean_sc_r as f64 * self.input_trim_lin;

        let (mut sig_l, mut sig_r, sc_proc_l, sc_proc_r) = match self.global.stereo_link_mode {
            StereoLinkMode::MidSide => {
                let mid = (trimmed_l + trimmed_r) * SQRT_HALF_F64;
                let side = (trimmed_l - trimmed_r) * SQRT_HALF_F64;
                let ext_mid = (ext_l + ext_r) * SQRT_HALF_F64;
                let ext_side = (ext_l - ext_r) * SQRT_HALF_F64;
                (mid, side, ext_mid, ext_side)
            }
            StereoLinkMode::Linked | StereoLinkMode::DualMono => {
                (trimmed_l, trimmed_r, ext_l, ext_r)
            }
        };

        let mut raw_l = [0.0f64; MAX_BANDS];
        let mut raw_r = [0.0f64; MAX_BANDS];
        let mut det_dbs = [SILENCE_DB_FLOOR; MAX_BANDS];
        let mut any_solo = false;
        let mut i = 0;
        while i < MAX_BANDS {
            if self.bands[i].config.enabled && self.bands[i].config.solo_listen {
                any_solo = true;
            }
            let (gl, gr, db, _) = self.bands[i].detect_sidechain(
                sig_l,
                sig_r,
                sc_proc_l,
                sc_proc_r,
                self.global.stereo_link_mode,
            );
            raw_l[i] = gl;
            raw_r[i] = gr;
            det_dbs[i] = db;
            i += 1;
        }

        let mut coupled_l = [0.0f64; MAX_BANDS];
        let mut coupled_r = [0.0f64; MAX_BANDS];
        if self.global.coupling_enabled && self.global.coupling_strength > 0.0 {
            let strength = clamp_f64(self.global.coupling_strength as f64, 0.0, 1.0);
            let mut b = 0;
            while b < MAX_BANDS {
                let mut sum_l = 0.0;
                let mut sum_r = 0.0;
                let mut w_sum = 0.0;
                if b > 0 {
                    let w = self.bands[b - 1].config.coupling_weight as f64;
                    sum_l += w * raw_l[b - 1];
                    sum_r += w * raw_r[b - 1];
                    w_sum += abs_f64(w);
                }
                if b + 1 < MAX_BANDS {
                    let w = self.bands[b + 1].config.coupling_weight as f64;
                    sum_l += w * raw_l[b + 1];
                    sum_r += w * raw_r[b + 1];
                    w_sum += abs_f64(w);
                }
                if w_sum > EPSILON_F64 {
                    let band_w = self.bands[b].config.coupling_weight as f64;
                    coupled_l[b] = clamp_f64(strength * band_w * (sum_l / w_sum), -6.0, 6.0);
                    coupled_r[b] = clamp_f64(strength * band_w * (sum_r / w_sum), -6.0, 6.0);
                }
                b += 1;
            }
        }

        let mut max_abs_dyn = 0.0f32;
        let mut solo_sum_l = 0.0;
        let mut solo_sum_r = 0.0;
        let mut band_idx = 0;
        while band_idx < MAX_BANDS {
            let is_solo =
                self.bands[band_idx].config.enabled && self.bands[band_idx].config.solo_listen;
            let (out_b_l, out_b_r) = self.bands[band_idx].process_audio_coupled(
                sig_l,
                sig_r,
                raw_l[band_idx],
                raw_r[band_idx],
                det_dbs[band_idx],
                coupled_l[band_idx],
                coupled_r[band_idx],
            );
            if any_solo {
                if is_solo {
                    solo_sum_l += out_b_l;
                    solo_sum_r += out_b_r;
                }
            } else {
                sig_l = out_b_l;
                sig_r = out_b_r;
            }
            let tel = self.bands[band_idx].telemetry;
            self.telemetry.bands[band_idx] = tel;
            max_abs_dyn = max_f32(max_abs_dyn, abs_f32(tel.smoothed_dynamic_gain_db));
            band_idx += 1;
        }
        if any_solo {
            sig_l = solo_sum_l;
            sig_r = solo_sum_r;
        }

        let (wet_l, wet_r) = match self.global.stereo_link_mode {
            StereoLinkMode::MidSide => {
                let l = (sig_l + sig_r) * SQRT_HALF_F64;
                let r = (sig_l - sig_r) * SQRT_HALF_F64;
                (l, r)
            }
            StereoLinkMode::Linked | StereoLinkMode::DualMono => (sig_l, sig_r),
        };

        let mix = clamp_f64(self.global.wet_mix as f64, 0.0, 1.0);
        let mixed_l = (dry_l * (1.0 - mix) + wet_l * self.output_trim_lin * mix) as f64;
        let mixed_r = (dry_r * (1.0 - mix) + wet_r * self.output_trim_lin * mix) as f64;
        let guarded_l = self.apply_soft_clip_guard(mixed_l);
        let guarded_r = self.apply_soft_clip_guard(mixed_r);
        let (final_l, nf_out_l) = sanitize_f32(guarded_l as f32);
        let (final_r, nf_out_r) = sanitize_f32(guarded_r as f32);
        if nf_out_l || nf_out_r {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }

        let out_energy = 0.5 * (guarded_l * guarded_l + guarded_r * guarded_r);
        self.out_rms_sq =
            flush_denormal_f64(out_energy + self.rms_meter_coeff * (self.out_rms_sq - out_energy));
        self.telemetry.output_peak_l = max_f32(self.telemetry.output_peak_l, abs_f32(final_l));
        self.telemetry.output_peak_r = max_f32(self.telemetry.output_peak_r, abs_f32(final_r));
        self.telemetry.input_rms_db = linear_to_db_f64(sqrt_f64(self.in_rms_sq)) as f32;
        self.telemetry.output_rms_db = linear_to_db_f64(sqrt_f64(self.out_rms_sq)) as f32;
        self.telemetry.max_abs_dynamic_gain_db = max_abs_dyn;
        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(DynamicEqError::InvalidFrameCount);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_with_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<(), DynamicEqError> {
        if left.is_empty()
            || left.len() != right.len()
            || left.len() != sc_left.len()
            || left.len() != sc_right.len()
        {
            return Err(DynamicEqError::InvalidFrameCount);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) =
                self.process_frame_with_sidechain(left[i], right[i], sc_left[i], sc_right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let (l, r) = self.process_frame(input, input);
        0.5 * (l + r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) -> Result<(), DynamicEqError> {
        if buffer.is_empty() {
            return Err(DynamicEqError::InvalidFrameCount);
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_mono_sample(buffer[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn measure_band_response_db(
        &self,
        band_index: usize,
        probe_freq_hz: f32,
        dynamic_gain_db: f32,
    ) -> Result<f32, DynamicEqError> {
        if band_index >= MAX_BANDS {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        if !probe_freq_hz.is_finite() || !dynamic_gain_db.is_finite() {
            return Err(DynamicEqError::NonFiniteInput);
        }
        let cfg = &self.bands[band_index].config;
        if !cfg.enabled || matches!(cfg.filter_kind, BandFilterKind::Bypass) {
            return Ok(0.0);
        }
        let total = cfg.static_gain_db + dynamic_gain_db;
        let mag = compute_svf_magnitude_db(
            cfg.filter_kind,
            self.global.sample_rate_hz as f64,
            cfg.freq_hz as f64,
            cfg.q as f64,
            total as f64,
            probe_freq_hz as f64,
        );
        Ok(mag as f32)
    }

    pub fn measure_composite_response_db(
        &self,
        probe_freq_hz: f32,
        use_current_dynamic_gain: bool,
    ) -> Result<f32, DynamicEqError> {
        if !probe_freq_hz.is_finite() {
            return Err(DynamicEqError::NonFiniteInput);
        }
        let mut total_db = 0.0f64;
        let mut i = 0;
        while i < MAX_BANDS {
            let cfg = &self.bands[i].config;
            if cfg.enabled && !matches!(cfg.filter_kind, BandFilterKind::Bypass) {
                let dyn_db = if use_current_dynamic_gain {
                    self.telemetry.bands[i].smoothed_dynamic_gain_db as f64
                } else {
                    0.0
                };
                total_db += compute_svf_magnitude_db(
                    cfg.filter_kind,
                    self.global.sample_rate_hz as f64,
                    cfg.freq_hz as f64,
                    cfg.q as f64,
                    cfg.static_gain_db as f64 + dyn_db,
                    probe_freq_hz as f64,
                );
            }
            i += 1;
        }
        Ok(total_db as f32)
    }

    pub fn reset_peaks(&mut self) {
        self.telemetry.input_peak_l = 0.0;
        self.telemetry.input_peak_r = 0.0;
        self.telemetry.output_peak_l = 0.0;
        self.telemetry.output_peak_r = 0.0;
    }

    pub fn snapshot_band_gains_db(&self) -> [f32; MAX_BANDS] {
        let mut out = [0.0f32; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = self.telemetry.bands[i].smoothed_dynamic_gain_db;
            i += 1;
        }
        out
    }

    pub fn snapshot_band_thresholds_db(&self) -> [f32; MAX_BANDS] {
        let mut out = [0.0f32; MAX_BANDS];
        let mut i = 0;
        while i < MAX_BANDS {
            out[i] = self.bands[i].config.threshold_db;
            i += 1;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TransferCurveSample {
    pub input_db: f32,
    pub dynamic_gain_db: f32,
    pub total_gain_db: f32,
}

pub fn sample_band_transfer_curve(
    config: &DynamicEqBandConfig,
    min_db: f32,
    max_db: f32,
    out: &mut [TransferCurveSample],
) -> Result<(), DynamicEqError> {
    if out.is_empty() {
        return Err(DynamicEqError::InvalidFrameCount);
    }
    if !min_db.is_finite() || !max_db.is_finite() || max_db <= min_db {
        return Err(DynamicEqError::InvalidThreshold);
    }
    let steps = out.len();
    let span = (max_db - min_db) as f64;
    let denom = if steps > 1 { (steps - 1) as f64 } else { 1.0 };
    let mut i = 0;
    while i < steps {
        let input_db = min_db as f64 + span * (i as f64 / denom);
        let dyn_db = compute_band_dynamic_gain_db(config, input_db);
        out[i] = TransferCurveSample {
            input_db: input_db as f32,
            dynamic_gain_db: dyn_db as f32,
            total_gain_db: (config.static_gain_db as f64 + dyn_db + config.makeup_gain_db as f64)
                as f32,
        };
        i += 1;
    }
    Ok(())
}

pub fn estimate_frequency_response_grid(
    dsp: &MultibandDynamicEqDsp,
    freqs_hz: &[f32],
    out_db: &mut [f32],
    use_current_dynamic_gain: bool,
) -> Result<(), DynamicEqError> {
    if freqs_hz.is_empty() || freqs_hz.len() != out_db.len() {
        return Err(DynamicEqError::InvalidFrameCount);
    }
    let mut i = 0;
    while i < freqs_hz.len() {
        out_db[i] = dsp.measure_composite_response_db(freqs_hz[i], use_current_dynamic_gain)?;
        i += 1;
    }
    Ok(())
}
