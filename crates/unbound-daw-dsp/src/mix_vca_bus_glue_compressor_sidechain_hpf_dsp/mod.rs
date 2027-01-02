#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const DEFAULT_THRESHOLD_DB: f64 = -12.0;

const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 40.0;
const DEFAULT_RATIO: f64 = 4.0;

const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const DEFAULT_KNEE_DB: f64 = 4.0;

const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 250.0;
const DEFAULT_ATTACK_MS: f64 = 10.0;

const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 3_000.0;
const DEFAULT_RELEASE_MS: f64 = 120.0;

const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 200.0;
const DEFAULT_HOLD_MS: f64 = 0.0;

const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const DEFAULT_MAKEUP_DB: f64 = 0.0;

const MIN_RANGE_DB: f64 = 0.0;
const MAX_RANGE_DB: f64 = 60.0;
const DEFAULT_RANGE_DB: f64 = 36.0;

const MIN_HEADROOM_DB: f64 = -12.0;
const MAX_HEADROOM_DB: f64 = 24.0;
const DEFAULT_HEADROOM_DB: f64 = 0.0;

const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const DEFAULT_MIX: f64 = 1.0;

const MIN_STEREO_LINK: f64 = 0.0;
const MAX_STEREO_LINK: f64 = 1.0;
const DEFAULT_STEREO_LINK: f64 = 1.0;

const MIN_SC_HPF_HZ: f64 = 10.0;
const MAX_SC_HPF_HZ: f64 = 1_200.0;
const DEFAULT_SC_HPF_HZ: f64 = 90.0;

const MIN_SC_HPF_Q: f64 = 0.35;
const MAX_SC_HPF_Q: f64 = 4.0;
const DEFAULT_SC_HPF_Q: f64 = 0.707_106_781_186_547_6;

const MIN_SC_TRIM_DB: f64 = -18.0;
const MAX_SC_TRIM_DB: f64 = 18.0;
const DEFAULT_SC_TRIM_DB: f64 = 0.0;

const MIN_RMS_WINDOW_MS: f64 = 1.0;
const MAX_RMS_WINDOW_MS: f64 = 100.0;
const DEFAULT_RMS_WINDOW_MS: f64 = 10.0;

const AUTO_RELEASE_FAST_MS: f64 = 75.0;
const AUTO_RELEASE_SLOW_MS: f64 = 950.0;
const AUTO_RELEASE_BLEND_ATTACK_MS: f64 = 80.0;
const AUTO_RELEASE_BLEND_RELEASE_MS: f64 = 450.0;
const AUTO_RELEASE_DEPTH_REF_DB: f64 = 8.0;

const PARAM_SMOOTH_MS: f64 = 6.0;
const METER_DECAY_MS: f64 = 180.0;
const METER_MIN_DB: f64 = -120.0;
const METER_MAX_DB: f64 = 24.0;
const FLOOR_LINEAR: f64 = 1.0e-12;
const DENORMAL_GUARD: f64 = 1.0e-24;
const EPSILON_F64: f64 = 1.0e-15;
const MAX_BLOCK_FRAMES: usize = 65_536;

const PI_F64: f64 = 3.141_592_653_589_793;
const TWO_PI_F64: f64 = 6.283_185_307_179_586;
const HALF_PI_F64: f64 = 1.570_796_326_794_896_6;
const LN2_F64: f64 = 0.693_147_180_559_945_3;
const INV_LN2_F64: f64 = 1.442_695_040_888_963_4;
const LN10_F64: f64 = 2.302_585_092_994_046;
const INV_LN10_F64: f64 = 0.434_294_481_903_251_8;
const SQRT2_F64: f64 = 1.414_213_562_373_095_1;
const INV_SQRT2_F64: f64 = 0.707_106_781_186_547_6;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

const TRANSFORMER_DRIVE: f64 = 1.35;
const HARD_CLIP_CEIL: f64 = 16.0;

#[inline]
fn is_finite_f64(value: f64) -> bool {
    value.is_finite()
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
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
fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if !is_finite_f64(value) {
        return low;
    }
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

#[inline]
fn sanitize_f64(value: f64) -> f64 {
    if !is_finite_f64(value) {
        0.0
    } else if abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_with_count(value: f64, count: &mut u64) -> f64 {
    if !is_finite_f64(value) {
        *count = count.saturating_add(1);
        0.0
    } else if abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

#[inline]
fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * clamp_f64(t, 0.0, 1.0)
}

fn sqrt_f64(x: f64) -> f64 {
    if !is_finite_f64(x) || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1).saturating_add(0x1ff8_0000_0000_0000);
    let mut y = f64::from_bits(approx_bits);
    if !is_finite_f64(y) || y <= 0.0 {
        y = x;
    }
    let mut idx = 0usize;
    while idx < 7 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

fn ln_f64(x: f64) -> f64 {
    if !is_finite_f64(x) || x <= 0.0 {
        return -27.631_021_115_928_547;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = raw_exp - 1023;
    if raw_exp == 0 {
        let scaled = x * f64::from_bits(0x4350_0000_0000_0000);
        let sbits = scaled.to_bits();
        let sexp = ((sbits >> 52) & 0x7ff) as i64;
        let smant = (sbits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
        m = f64::from_bits(smant);
        k = sexp - 1023 - 54;
    }
    if m > SQRT2_F64 {
        m *= 0.5;
        k += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 1usize;
    while n < 12 {
        term *= u2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN2_F64
}

fn exp_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x6bb0_0000_0000_0000);
    }
    let scaled = x * INV_LN2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN2_F64;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0 + r * (1.0 / 5_040.0 + r * (1.0 / 40_320.0))))))));
    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::from_bits(0x6bb0_0000_0000_0000);
    }
    let pow2 = f64::from_bits((biased as u64) << 52);
    poly * pow2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10_F64
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    if !is_finite_f64(db) || db <= METER_MIN_DB {
        return 0.0;
    }
    pow10_f64(clamp_f64(db, METER_MIN_DB, 60.0) * 0.05)
}

#[inline]
fn lin_to_db(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(sanitize_f64(lin)), FLOOR_LINEAR);
    clamp_f64(20.0 * log10_f64(safe), METER_MIN_DB, METER_MAX_DB + 36.0)
}

#[inline]
fn lin_to_db_meter(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(sanitize_f64(lin)), FLOOR_LINEAR);
    clamp_f64(20.0 * log10_f64(safe), METER_MIN_DB, METER_MAX_DB)
}

fn sin_cos_f64(angle_rad: f64) -> (f64, f64) {
    if !is_finite_f64(angle_rad) {
        return (0.0, 1.0);
    }
    let turns = angle_rad / TWO_PI_F64;
    let rounded = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut x = angle_rad - (rounded as f64) * TWO_PI_F64;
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
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0
                                + x2 * (1.0 / 6_227_020_800.0 - x2 / 1_307_674_368_000.0)))))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0
                            + x2 * (1.0 / 479_001_600.0
                                + x2 * (-1.0 / 87_178_291_200.0 + x2 / 20_922_789_888_000.0)))))));
    (s, c * sign_cos)
}

fn tanh_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[inline]
fn ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let ms = max_f64(sanitize_f64(time_ms), 0.01);
    let samples = ms * 0.001 * sr;
    exp_f64(-1.0 / max_f64(samples, 1.0))
}

#[inline]
fn ms_to_samples(time_ms: f64, sample_rate_hz: f64) -> u32 {
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let ms = max_f64(sanitize_f64(time_ms), 0.0);
    let raw = ms * 0.001 * sr;
    if raw <= 0.0 {
        0
    } else if raw >= (u32::MAX as f64) {
        u32::MAX
    } else {
        (raw + 0.5) as u32
    }
}

#[inline]
fn fnv1a_u64(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        idx += 1;
    }
    hash
}

#[inline]
fn hash_f64_quantized(hash: u64, value: f64) -> u64 {
    let scaled = if is_finite_f64(value) {
        (clamp_f64(value, -1.0e6, 1.0e6) * 10_000.0) as i64
    } else {
        0
    };
    fnv1a_u64(hash, &scaled.to_le_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaBusGlueError {
    InvalidSampleRateHz,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidMakeupDb,
    InvalidRangeDb,
    InvalidHeadroomDb,
    InvalidMix,
    InvalidStereoLink,
    InvalidSidechainHpfHz,
    InvalidSidechainHpfQ,
    InvalidSidechainTrimDb,
    InvalidRmsWindowMs,
    InvalidAutoReleaseTimes,
    BlockLengthMismatch,
    BlockTooLarge,
    InterleavedOddLength,
    NonFiniteTransferInput,
    OutputBufferMismatch,
    SnapshotChecksumMismatch,
}

impl VcaBusGlueError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRateHz => "E_SAMPLE_RATE",
            Self::InvalidThresholdDb => "E_THRESHOLD",
            Self::InvalidRatio => "E_RATIO",
            Self::InvalidKneeDb => "E_KNEE",
            Self::InvalidAttackMs => "E_ATTACK",
            Self::InvalidReleaseMs => "E_RELEASE",
            Self::InvalidHoldMs => "E_HOLD",
            Self::InvalidMakeupDb => "E_MAKEUP",
            Self::InvalidRangeDb => "E_RANGE",
            Self::InvalidHeadroomDb => "E_HEADROOM",
            Self::InvalidMix => "E_MIX",
            Self::InvalidStereoLink => "E_STEREO_LINK",
            Self::InvalidSidechainHpfHz => "E_SC_HPF_HZ",
            Self::InvalidSidechainHpfQ => "E_SC_HPF_Q",
            Self::InvalidSidechainTrimDb => "E_SC_TRIM",
            Self::InvalidRmsWindowMs => "E_RMS_WINDOW",
            Self::InvalidAutoReleaseTimes => "E_AUTO_RELEASE",
            Self::BlockLengthMismatch => "E_BLOCK_LEN_MISMATCH",
            Self::BlockTooLarge => "E_BLOCK_TOO_LARGE",
            Self::InterleavedOddLength => "E_INTERLEAVED_ODD",
            Self::NonFiniteTransferInput => "E_NON_FINITE_INPUT",
            Self::OutputBufferMismatch => "E_OUTPUT_MISMATCH",
            Self::SnapshotChecksumMismatch => "E_SNAPSHOT_CHECKSUM",
        }
    }

    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRateHz => "采样率超出有效范围（8000 Hz 至 384000 Hz）",
            Self::InvalidThresholdDb => "压缩阈值超出有效范围（-60 dB 至 +12 dB）",
            Self::InvalidRatio => "压缩比率超出有效范围（1.0 至 40.0）",
            Self::InvalidKneeDb => "软拐点宽度超出有效范围（0 dB 至 24 dB）",
            Self::InvalidAttackMs => "起音时间超出有效范围（0.05 ms 至 250 ms）",
            Self::InvalidReleaseMs => "释放时间超出有效范围（5 ms 至 3000 ms）",
            Self::InvalidHoldMs => "保持时间超出有效范围（0 ms 至 200 ms）",
            Self::InvalidMakeupDb => "补偿增益超出有效范围（-24 dB 至 +24 dB）",
            Self::InvalidRangeDb => "最大增益衰减上限超出有效范围（0 dB 至 60 dB）",
            Self::InvalidHeadroomDb => "工作余量校准超出有效范围（-12 dB 至 +24 dB）",
            Self::InvalidMix => "干湿并混比例超出有效范围（0.0 至 1.0）",
            Self::InvalidStereoLink => "立体声链接权重超出有效范围（0.0 至 1.0）",
            Self::InvalidSidechainHpfHz => "侧链高通截止频率超出有效范围（10 Hz 至 1200 Hz）",
            Self::InvalidSidechainHpfQ => "侧链高通品质因数超出有效范围（0.35 至 4.0）",
            Self::InvalidSidechainTrimDb => "侧链电平微调超出有效范围（-18 dB 至 +18 dB）",
            Self::InvalidRmsWindowMs => "均方根检测窗口超出有效范围（1 ms 至 100 ms）",
            Self::InvalidAutoReleaseTimes => "自动释放快慢时间常数无效（快时间必须小于慢时间）",
            Self::BlockLengthMismatch => "左右声道或外部侧链缓冲区长度不一致",
            Self::BlockTooLarge => "单次处理块帧数超过最大限制（65536 帧）",
            Self::InterleavedOddLength => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteTransferInput => "传输曲线输入包含非有限浮点数值",
            Self::OutputBufferMismatch => "传输曲线输出缓冲区长度与输入不一致",
            Self::SnapshotChecksumMismatch => "压缩器参数快照校验和不匹配，已拒绝恢复",
        }
    }

    pub fn is_recoverable(&self) -> bool {
        !matches!(self, Self::SnapshotChecksumMismatch)
    }
}

impl fmt::Display for VcaBusGlueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    HybridPeakRms,
}

impl DetectorMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测",
            Self::HybridPeakRms => "峰均混合检测",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Peak => 0,
            Self::Rms => 1,
            Self::HybridPeakRms => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseMode {
    Fixed,
    AutoDualTimeConstant,
    ProgramDependent,
}

impl ReleaseMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Fixed => "固定释放",
            Self::AutoDualTimeConstant => "自动双时间常数释放",
            Self::ProgramDependent => "节目自适应释放",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Fixed => 0,
            Self::AutoDualTimeConstant => 1,
            Self::ProgramDependent => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
    MidOnly,
    SideOnly,
}

impl SidechainSource {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Internal => "内部立体声",
            Self::External => "外部侧链",
            Self::MidOnly => "中置信号",
            Self::SideOnly => "侧置信号",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Internal => 0,
            Self::External => 1,
            Self::MidOnly => 2,
            Self::SideOnly => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainHpfSlope {
    Off,
    Slope12DbOct,
    Slope24DbOct,
}

impl SidechainHpfSlope {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Slope12DbOct => "12 dB/倍频程",
            Self::Slope24DbOct => "24 dB/倍频程",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Slope12DbOct => 1,
            Self::Slope24DbOct => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Independent,
    MaxPeak,
    EnergySum,
    WeightedBlend,
}

impl StereoLinkMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Independent => "双声道独立",
            Self::MaxPeak => "最大峰值链接",
            Self::EnergySum => "能量求和链接",
            Self::WeightedBlend => "加权平均链接",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Independent => 0,
            Self::MaxPeak => 1,
            Self::EnergySum => 2,
            Self::WeightedBlend => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendCurve {
    Linear,
    EqualPower,
    ConstantAmplitude,
}

impl BlendCurve {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性并混",
            Self::EqualPower => "等功率并混",
            Self::ConstantAmplitude => "恒幅度补偿",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::ConstantAmplitude => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationStage {
    Bypass,
    CleanVca,
    WarmTransformer,
}

impl SaturationStage {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bypass => "直通",
            Self::CleanVca => "纯净压控放大",
            Self::WarmTransformer => "温暖变压器染色",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::CleanVca => 1,
            Self::WarmTransformer => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GluePreset {
    MasterGlueSubtle,
    DrumBusPunch,
    VocalBusSmooth,
    MixBusAutoGlue,
    ParallelCrush,
    BroadcastControl,
}

impl GluePreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MasterGlueSubtle => "母带微黏合",
            Self::DrumBusPunch => "鼓组冲击黏合",
            Self::VocalBusSmooth => "人声总线顺滑",
            Self::MixBusAutoGlue => "混音总线自动释放",
            Self::ParallelCrush => "平行重度压缩",
            Self::BroadcastControl => "广播动态控制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaBusGlueConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub makeup_db: f64,
    pub auto_makeup: bool,
    pub range_db: f64,
    pub headroom_db: f64,
    pub mix: f64,
    pub blend_curve: BlendCurve,
    pub stereo_link: f64,
    pub stereo_link_mode: StereoLinkMode,
    pub sidechain_source: SidechainSource,
    pub sidechain_hpf_hz: f64,
    pub sidechain_hpf_q: f64,
    pub sidechain_hpf_slope: SidechainHpfSlope,
    pub sidechain_trim_db: f64,
    pub detector_mode: DetectorMode,
    pub rms_window_ms: f64,
    pub release_mode: ReleaseMode,
    pub auto_release_fast_ms: f64,
    pub auto_release_slow_ms: f64,
    pub saturation_stage: SaturationStage,
    pub bypass: bool,
}

impl Default for VcaBusGlueConfig {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl VcaBusGlueConfig {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            knee_db: DEFAULT_KNEE_DB,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            hold_ms: DEFAULT_HOLD_MS,
            makeup_db: DEFAULT_MAKEUP_DB,
            auto_makeup: false,
            range_db: DEFAULT_RANGE_DB,
            headroom_db: DEFAULT_HEADROOM_DB,
            mix: DEFAULT_MIX,
            blend_curve: BlendCurve::Linear,
            stereo_link: DEFAULT_STEREO_LINK,
            stereo_link_mode: StereoLinkMode::MaxPeak,
            sidechain_source: SidechainSource::Internal,
            sidechain_hpf_hz: DEFAULT_SC_HPF_HZ,
            sidechain_hpf_q: DEFAULT_SC_HPF_Q,
            sidechain_hpf_slope: SidechainHpfSlope::Slope12DbOct,
            sidechain_trim_db: DEFAULT_SC_TRIM_DB,
            detector_mode: DetectorMode::HybridPeakRms,
            rms_window_ms: DEFAULT_RMS_WINDOW_MS,
            release_mode: ReleaseMode::AutoDualTimeConstant,
            auto_release_fast_ms: AUTO_RELEASE_FAST_MS,
            auto_release_slow_ms: AUTO_RELEASE_SLOW_MS,
            saturation_stage: SaturationStage::CleanVca,
            bypass: false,
        }
    }

    pub fn from_preset(preset: GluePreset, sample_rate_hz: f64) -> Self {
        let mut cfg = Self::new(sample_rate_hz);
        match preset {
            GluePreset::MasterGlueSubtle => {
                cfg.threshold_db = -10.0;
                cfg.ratio = 2.0;
                cfg.knee_db = 6.0;
                cfg.attack_ms = 30.0;
                cfg.release_ms = 100.0;
                cfg.release_mode = ReleaseMode::AutoDualTimeConstant;
                cfg.sidechain_hpf_hz = 110.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope12DbOct;
                cfg.stereo_link = 0.85;
                cfg.stereo_link_mode = StereoLinkMode::EnergySum;
                cfg.mix = 1.0;
                cfg.makeup_db = 1.0;
                cfg.range_db = 8.0;
                cfg.saturation_stage = SaturationStage::CleanVca;
            }
            GluePreset::DrumBusPunch => {
                cfg.threshold_db = -16.0;
                cfg.ratio = 4.0;
                cfg.knee_db = 3.0;
                cfg.attack_ms = 10.0;
                cfg.release_ms = 80.0;
                cfg.release_mode = ReleaseMode::Fixed;
                cfg.sidechain_hpf_hz = 140.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope12DbOct;
                cfg.stereo_link = 0.7;
                cfg.stereo_link_mode = StereoLinkMode::WeightedBlend;
                cfg.detector_mode = DetectorMode::Peak;
                cfg.mix = 0.85;
                cfg.blend_curve = BlendCurve::EqualPower;
                cfg.makeup_db = 3.0;
                cfg.saturation_stage = SaturationStage::WarmTransformer;
            }
            GluePreset::VocalBusSmooth => {
                cfg.threshold_db = -18.0;
                cfg.ratio = 3.0;
                cfg.knee_db = 8.0;
                cfg.attack_ms = 3.0;
                cfg.release_ms = 150.0;
                cfg.release_mode = ReleaseMode::ProgramDependent;
                cfg.sidechain_hpf_hz = 180.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope12DbOct;
                cfg.stereo_link = 0.5;
                cfg.detector_mode = DetectorMode::Rms;
                cfg.rms_window_ms = 16.0;
                cfg.mix = 1.0;
                cfg.makeup_db = 2.5;
            }
            GluePreset::MixBusAutoGlue => {
                cfg.threshold_db = -14.0;
                cfg.ratio = 4.0;
                cfg.knee_db = 4.5;
                cfg.attack_ms = 10.0;
                cfg.release_ms = 120.0;
                cfg.release_mode = ReleaseMode::AutoDualTimeConstant;
                cfg.auto_release_fast_ms = 75.0;
                cfg.auto_release_slow_ms = 950.0;
                cfg.sidechain_hpf_hz = 95.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope12DbOct;
                cfg.stereo_link = 1.0;
                cfg.stereo_link_mode = StereoLinkMode::MaxPeak;
                cfg.mix = 1.0;
                cfg.makeup_db = 1.5;
            }
            GluePreset::ParallelCrush => {
                cfg.threshold_db = -28.0;
                cfg.ratio = 10.0;
                cfg.knee_db = 2.0;
                cfg.attack_ms = 0.3;
                cfg.release_ms = 90.0;
                cfg.release_mode = ReleaseMode::AutoDualTimeConstant;
                cfg.sidechain_hpf_hz = 160.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope24DbOct;
                cfg.stereo_link = 0.9;
                cfg.mix = 0.35;
                cfg.blend_curve = BlendCurve::EqualPower;
                cfg.makeup_db = 6.0;
                cfg.saturation_stage = SaturationStage::WarmTransformer;
            }
            GluePreset::BroadcastControl => {
                cfg.threshold_db = -20.0;
                cfg.ratio = 6.0;
                cfg.knee_db = 3.0;
                cfg.attack_ms = 1.0;
                cfg.release_ms = 220.0;
                cfg.hold_ms = 15.0;
                cfg.release_mode = ReleaseMode::ProgramDependent;
                cfg.sidechain_hpf_hz = 120.0;
                cfg.sidechain_hpf_slope = SidechainHpfSlope::Slope24DbOct;
                cfg.stereo_link = 1.0;
                cfg.stereo_link_mode = StereoLinkMode::EnergySum;
                cfg.mix = 1.0;
                cfg.range_db = 18.0;
                cfg.auto_makeup = true;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), VcaBusGlueError> {
        if !is_finite_f64(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VcaBusGlueError::InvalidSampleRateHz);
        }
        if !is_finite_f64(self.threshold_db)
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(VcaBusGlueError::InvalidThresholdDb);
        }
        if !is_finite_f64(self.ratio) || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(VcaBusGlueError::InvalidRatio);
        }
        if !is_finite_f64(self.knee_db) || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB
        {
            return Err(VcaBusGlueError::InvalidKneeDb);
        }
        if !is_finite_f64(self.attack_ms)
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(VcaBusGlueError::InvalidAttackMs);
        }
        if !is_finite_f64(self.release_ms)
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(VcaBusGlueError::InvalidReleaseMs);
        }
        if !is_finite_f64(self.hold_ms) || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS
        {
            return Err(VcaBusGlueError::InvalidHoldMs);
        }
        if !is_finite_f64(self.makeup_db)
            || self.makeup_db < MIN_MAKEUP_DB
            || self.makeup_db > MAX_MAKEUP_DB
        {
            return Err(VcaBusGlueError::InvalidMakeupDb);
        }
        if !is_finite_f64(self.range_db)
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(VcaBusGlueError::InvalidRangeDb);
        }
        if !is_finite_f64(self.headroom_db)
            || self.headroom_db < MIN_HEADROOM_DB
            || self.headroom_db > MAX_HEADROOM_DB
        {
            return Err(VcaBusGlueError::InvalidHeadroomDb);
        }
        if !is_finite_f64(self.mix) || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(VcaBusGlueError::InvalidMix);
        }
        if !is_finite_f64(self.stereo_link)
            || self.stereo_link < MIN_STEREO_LINK
            || self.stereo_link > MAX_STEREO_LINK
        {
            return Err(VcaBusGlueError::InvalidStereoLink);
        }
        if !is_finite_f64(self.sidechain_hpf_hz)
            || self.sidechain_hpf_hz < MIN_SC_HPF_HZ
            || self.sidechain_hpf_hz > MAX_SC_HPF_HZ
        {
            return Err(VcaBusGlueError::InvalidSidechainHpfHz);
        }
        if !is_finite_f64(self.sidechain_hpf_q)
            || self.sidechain_hpf_q < MIN_SC_HPF_Q
            || self.sidechain_hpf_q > MAX_SC_HPF_Q
        {
            return Err(VcaBusGlueError::InvalidSidechainHpfQ);
        }
        if !is_finite_f64(self.sidechain_trim_db)
            || self.sidechain_trim_db < MIN_SC_TRIM_DB
            || self.sidechain_trim_db > MAX_SC_TRIM_DB
        {
            return Err(VcaBusGlueError::InvalidSidechainTrimDb);
        }
        if !is_finite_f64(self.rms_window_ms)
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(VcaBusGlueError::InvalidRmsWindowMs);
        }
        if !is_finite_f64(self.auto_release_fast_ms)
            || !is_finite_f64(self.auto_release_slow_ms)
            || self.auto_release_fast_ms < MIN_RELEASE_MS
            || self.auto_release_slow_ms > MAX_RELEASE_MS
            || self.auto_release_fast_ms >= self.auto_release_slow_ms
        {
            return Err(VcaBusGlueError::InvalidAutoReleaseTimes);
        }
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        let mut out = *self;
        out.sample_rate_hz = clamp_f64(out.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        out.threshold_db = clamp_f64(out.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB);
        out.ratio = clamp_f64(out.ratio, MIN_RATIO, MAX_RATIO);
        out.knee_db = clamp_f64(out.knee_db, MIN_KNEE_DB, MAX_KNEE_DB);
        out.attack_ms = clamp_f64(out.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS);
        out.release_ms = clamp_f64(out.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS);
        out.hold_ms = clamp_f64(out.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS);
        out.makeup_db = clamp_f64(out.makeup_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB);
        out.range_db = clamp_f64(out.range_db, MIN_RANGE_DB, MAX_RANGE_DB);
        out.headroom_db = clamp_f64(out.headroom_db, MIN_HEADROOM_DB, MAX_HEADROOM_DB);
        out.mix = clamp_f64(out.mix, MIN_MIX, MAX_MIX);
        out.stereo_link = clamp_f64(out.stereo_link, MIN_STEREO_LINK, MAX_STEREO_LINK);
        out.sidechain_hpf_hz = clamp_f64(out.sidechain_hpf_hz, MIN_SC_HPF_HZ, MAX_SC_HPF_HZ);
        out.sidechain_hpf_q = clamp_f64(out.sidechain_hpf_q, MIN_SC_HPF_Q, MAX_SC_HPF_Q);
        out.sidechain_trim_db = clamp_f64(out.sidechain_trim_db, MIN_SC_TRIM_DB, MAX_SC_TRIM_DB);
        out.rms_window_ms = clamp_f64(out.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS);
        out.auto_release_fast_ms = clamp_f64(
            out.auto_release_fast_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS - 1.0,
        );
        out.auto_release_slow_ms = clamp_f64(
            out.auto_release_slow_ms,
            out.auto_release_fast_ms + 1.0,
            MAX_RELEASE_MS,
        );
        out
    }

    pub fn effective_makeup_db(&self) -> f64 {
        if self.auto_makeup {
            let slope = 1.0 - (1.0 / max_f64(self.ratio, MIN_RATIO));
            let estimated = clamp_f64(
                abs_f64(min_f64(self.threshold_db, 0.0)) * slope * 0.45,
                0.0,
                MAX_MAKEUP_DB,
            );
            clamp_f64(estimated + self.makeup_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB)
        } else {
            clamp_f64(self.makeup_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB)
        }
    }

    pub fn snapshot_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = hash_f64_quantized(h, self.sample_rate_hz);
        h = hash_f64_quantized(h, self.threshold_db);
        h = hash_f64_quantized(h, self.ratio);
        h = hash_f64_quantized(h, self.knee_db);
        h = hash_f64_quantized(h, self.attack_ms);
        h = hash_f64_quantized(h, self.release_ms);
        h = hash_f64_quantized(h, self.hold_ms);
        h = hash_f64_quantized(h, self.makeup_db);
        h = hash_f64_quantized(h, self.range_db);
        h = hash_f64_quantized(h, self.headroom_db);
        h = hash_f64_quantized(h, self.mix);
        h = hash_f64_quantized(h, self.stereo_link);
        h = hash_f64_quantized(h, self.sidechain_hpf_hz);
        h = hash_f64_quantized(h, self.sidechain_hpf_q);
        h = hash_f64_quantized(h, self.sidechain_trim_db);
        h = hash_f64_quantized(h, self.rms_window_ms);
        h = hash_f64_quantized(h, self.auto_release_fast_ms);
        h = hash_f64_quantized(h, self.auto_release_slow_ms);
        let flags = [
            u8::from(self.auto_makeup),
            u8::from(self.bypass),
            self.blend_curve.tag(),
            self.stereo_link_mode.tag(),
            self.sidechain_source.tag(),
            self.sidechain_hpf_slope.tag(),
            self.detector_mode.tag(),
            self.release_mode.tag(),
            self.saturation_stage.tag(),
        ];
        fnv1a_u64(h, &flags)
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothParam {
    current: f64,
    target: f64,
    coeff: f64,
}

impl SmoothParam {
    fn new(initial: f64, smooth_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: ms_to_coeff(smooth_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = sanitize_f64(target);
    }

    fn snap(&mut self, value: f64) {
        let clean = sanitize_f64(value);
        self.current = clean;
        self.target = clean;
    }

    fn set_sample_rate(&mut self, smooth_ms: f64, sample_rate_hz: f64) {
        self.coeff = ms_to_coeff(smooth_ms, sample_rate_hz);
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current = sanitize_f64(self.current);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadSection {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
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

    fn configure_hpf(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let max_fc = sr * 0.45;
        let fc = clamp_f64(cutoff_hz, MIN_SC_HPF_HZ, max_fc);
        let q_safe = clamp_f64(q, MIN_SC_HPF_Q, MAX_SC_HPF_Q);
        let omega = TWO_PI_F64 * fc / sr;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = if abs_f64(a0) > EPSILON_F64 {
            1.0 / a0
        } else {
            1.0
        };
        let one_plus_cos = 1.0 + cos_w;
        self.b0 = (one_plus_cos * 0.5) * inv_a0;
        self.b1 = -one_plus_cos * inv_a0;
        self.b2 = (one_plus_cos * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let input = sanitize_f64(x);
        let y = self.b0 * input + self.z1;
        self.z1 = sanitize_f64(self.b1 * input - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * input - self.a2 * y);
        sanitize_f64(y)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn magnitude_squared(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let f = clamp_f64(freq_hz, 1.0, sr * 0.499);
        let w = TWO_PI_F64 * f / sr;
        let (sin1, cos1) = sin_cos_f64(w);
        let (sin2, cos2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f64(den_re * den_re + den_im * den_im, FLOOR_LINEAR);
        num_sq / den_sq
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SidechainBiquadHpf {
    stage1: BiquadSection,
    stage2: BiquadSection,
    slope: SidechainHpfSlope,
    cutoff_hz: f64,
    q: f64,
    sample_rate_hz: f64,
}

impl SidechainBiquadHpf {
    pub fn new(cutoff_hz: f64, q: f64, slope: SidechainHpfSlope, sample_rate_hz: f64) -> Self {
        let mut hpf = Self {
            stage1: BiquadSection::identity(),
            stage2: BiquadSection::identity(),
            slope,
            cutoff_hz,
            q,
            sample_rate_hz,
        };
        hpf.update_coeffs(cutoff_hz, q, slope, sample_rate_hz);
        hpf
    }

    pub fn update_coeffs(
        &mut self,
        cutoff_hz: f64,
        q: f64,
        slope: SidechainHpfSlope,
        sample_rate_hz: f64,
    ) {
        self.cutoff_hz = clamp_f64(cutoff_hz, MIN_SC_HPF_HZ, MAX_SC_HPF_HZ);
        self.q = clamp_f64(q, MIN_SC_HPF_Q, MAX_SC_HPF_Q);
        self.slope = slope;
        self.sample_rate_hz = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        match slope {
            SidechainHpfSlope::Off => {
                self.stage1 = BiquadSection::identity();
                self.stage2 = BiquadSection::identity();
            }
            SidechainHpfSlope::Slope12DbOct => {
                self.stage1
                    .configure_hpf(self.cutoff_hz, self.q, self.sample_rate_hz);
                self.stage2 = BiquadSection::identity();
            }
            SidechainHpfSlope::Slope24DbOct => {
                let lr_q = clamp_f64(self.q * INV_SQRT2_F64, MIN_SC_HPF_Q, MAX_SC_HPF_Q);
                self.stage1
                    .configure_hpf(self.cutoff_hz, lr_q, self.sample_rate_hz);
                self.stage2
                    .configure_hpf(self.cutoff_hz, self.q, self.sample_rate_hz);
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f64) -> f64 {
        match self.slope {
            SidechainHpfSlope::Off => sanitize_f64(sample),
            SidechainHpfSlope::Slope12DbOct => self.stage1.process(sample),
            SidechainHpfSlope::Slope24DbOct => {
                let mid = self.stage1.process(sample);
                self.stage2.process(mid)
            }
        }
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        let mag_sq = match self.slope {
            SidechainHpfSlope::Off => 1.0,
            SidechainHpfSlope::Slope12DbOct => {
                self.stage1.magnitude_squared(freq_hz, self.sample_rate_hz)
            }
            SidechainHpfSlope::Slope24DbOct => {
                self.stage1.magnitude_squared(freq_hz, self.sample_rate_hz)
                    * self.stage2.magnitude_squared(freq_hz, self.sample_rate_hz)
            }
        };
        clamp_f64(
            10.0 * log10_f64(max_f64(mag_sq, FLOOR_LINEAR)),
            METER_MIN_DB,
            24.0,
        )
    }

    pub fn dc_gain_db(&self) -> f64 {
        self.magnitude_response_db(1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VcaGainComputer {
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    range_db: f64,
    headroom_db: f64,
}

impl VcaGainComputer {
    pub fn new(config: &VcaBusGlueConfig) -> Self {
        Self {
            threshold_db: config.threshold_db,
            ratio: config.ratio,
            knee_db: config.knee_db,
            range_db: config.range_db,
            headroom_db: config.headroom_db,
        }
    }

    pub fn update(&mut self, config: &VcaBusGlueConfig) {
        self.threshold_db = config.threshold_db;
        self.ratio = max_f64(config.ratio, MIN_RATIO);
        self.knee_db = max_f64(config.knee_db, 0.0);
        self.range_db = clamp_f64(config.range_db, MIN_RANGE_DB, MAX_RANGE_DB);
        self.headroom_db = clamp_f64(config.headroom_db, MIN_HEADROOM_DB, MAX_HEADROOM_DB);
    }

    #[inline]
    pub fn compute_gain_reduction_db(&self, detector_db: f64) -> f64 {
        if self.ratio <= 1.0 + 1.0e-6 || self.range_db <= 0.0 {
            return 0.0;
        }
        let level_db = sanitize_f64(detector_db) - self.headroom_db;
        let slope = 1.0 - (1.0 / self.ratio);
        let half_knee = self.knee_db * 0.5;
        let over = level_db - self.threshold_db;
        let raw_gr = if self.knee_db <= 1.0e-6 {
            if over <= 0.0 { 0.0 } else { over * slope }
        } else if over <= -half_knee {
            0.0
        } else if over >= half_knee {
            over * slope
        } else {
            let x = over + half_knee;
            (x * x) / (2.0 * self.knee_db) * slope
        };
        clamp_f64(raw_gr, 0.0, self.range_db)
    }

    #[inline]
    pub fn transfer_output_db(&self, input_db: f64) -> f64 {
        let gr = self.compute_gain_reduction_db(input_db);
        input_db - gr
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AutoReleaseEnvelope {
    env_db: f64,
    fast_env_db: f64,
    slow_env_db: f64,
    slow_weight: f64,
    effective_release_ms: f64,
    hold_counter: u32,
    hold_samples: u32,
    attack_coeff: f64,
    fixed_release_coeff: f64,
    fast_release_coeff: f64,
    slow_release_coeff: f64,
    blend_attack_coeff: f64,
    blend_release_coeff: f64,
    release_ms: f64,
    fast_ms: f64,
    slow_ms: f64,
    mode: ReleaseMode,
    sample_rate_hz: f64,
}

impl AutoReleaseEnvelope {
    pub fn new(config: &VcaBusGlueConfig) -> Self {
        let mut env = Self {
            env_db: 0.0,
            fast_env_db: 0.0,
            slow_env_db: 0.0,
            slow_weight: 0.0,
            effective_release_ms: config.release_ms,
            hold_counter: 0,
            hold_samples: ms_to_samples(config.hold_ms, config.sample_rate_hz),
            attack_coeff: 0.0,
            fixed_release_coeff: 0.0,
            fast_release_coeff: 0.0,
            slow_release_coeff: 0.0,
            blend_attack_coeff: 0.0,
            blend_release_coeff: 0.0,
            release_ms: config.release_ms,
            fast_ms: config.auto_release_fast_ms,
            slow_ms: config.auto_release_slow_ms,
            mode: config.release_mode,
            sample_rate_hz: config.sample_rate_hz,
        };
        env.update(config);
        env
    }

    pub fn update(&mut self, config: &VcaBusGlueConfig) {
        self.sample_rate_hz = clamp_f64(
            config.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        );
        self.mode = config.release_mode;
        self.release_ms = clamp_f64(config.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS);
        self.fast_ms = clamp_f64(
            config.auto_release_fast_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS - 1.0,
        );
        self.slow_ms = clamp_f64(
            config.auto_release_slow_ms,
            self.fast_ms + 1.0,
            MAX_RELEASE_MS,
        );
        self.hold_samples = ms_to_samples(config.hold_ms, self.sample_rate_hz);
        self.attack_coeff = ms_to_coeff(config.attack_ms, self.sample_rate_hz);
        self.fixed_release_coeff = ms_to_coeff(self.release_ms, self.sample_rate_hz);
        self.fast_release_coeff = ms_to_coeff(self.fast_ms, self.sample_rate_hz);
        self.slow_release_coeff = ms_to_coeff(self.slow_ms, self.sample_rate_hz);
        self.blend_attack_coeff = ms_to_coeff(AUTO_RELEASE_BLEND_ATTACK_MS, self.sample_rate_hz);
        self.blend_release_coeff = ms_to_coeff(AUTO_RELEASE_BLEND_RELEASE_MS, self.sample_rate_hz);
    }

    pub fn reset(&mut self) {
        self.env_db = 0.0;
        self.fast_env_db = 0.0;
        self.slow_env_db = 0.0;
        self.slow_weight = 0.0;
        self.effective_release_ms = match self.mode {
            ReleaseMode::Fixed => self.release_ms,
            ReleaseMode::AutoDualTimeConstant => self.fast_ms,
            ReleaseMode::ProgramDependent => self.release_ms,
        };
        self.hold_counter = 0;
    }

    #[inline]
    pub fn step(&mut self, target_gr_db: f64) -> f64 {
        let target = clamp_f64(target_gr_db, 0.0, MAX_RANGE_DB);
        if target >= self.fast_env_db {
            self.fast_env_db = target + self.attack_coeff * (self.fast_env_db - target);
        } else {
            self.fast_env_db = target + self.fast_release_coeff * (self.fast_env_db - target);
        }
        if target >= self.slow_env_db {
            let slow_atk = ms_to_coeff(AUTO_RELEASE_BLEND_ATTACK_MS * 0.5, self.sample_rate_hz);
            self.slow_env_db = target + slow_atk * (self.slow_env_db - target);
        } else {
            self.slow_env_db = target + self.slow_release_coeff * (self.slow_env_db - target);
        }
        let sustain_drive = clamp_f64(self.slow_env_db / AUTO_RELEASE_DEPTH_REF_DB, 0.0, 1.0);
        if sustain_drive > self.slow_weight {
            self.slow_weight =
                sustain_drive + self.blend_attack_coeff * (self.slow_weight - sustain_drive);
        } else {
            self.slow_weight =
                sustain_drive + self.blend_release_coeff * (self.slow_weight - sustain_drive);
        }
        self.slow_weight = clamp_f64(self.slow_weight, 0.0, 1.0);

        match self.mode {
            ReleaseMode::Fixed => {
                self.effective_release_ms = self.release_ms;
                if target >= self.env_db {
                    self.env_db = target + self.attack_coeff * (self.env_db - target);
                    self.hold_counter = self.hold_samples;
                } else if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    self.env_db = target + self.fixed_release_coeff * (self.env_db - target);
                }
            }
            ReleaseMode::AutoDualTimeConstant => {
                let dual_target = lerp_f64(self.fast_env_db, self.slow_env_db, self.slow_weight);
                self.effective_release_ms = lerp_f64(self.fast_ms, self.slow_ms, self.slow_weight);
                if target >= self.env_db {
                    self.env_db = target + self.attack_coeff * (self.env_db - target);
                    self.hold_counter = self.hold_samples;
                } else if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    let combined = max_f64(dual_target, 0.0);
                    let smooth = ms_to_coeff(self.effective_release_ms, self.sample_rate_hz);
                    self.env_db = min_f64(combined, target + smooth * (self.env_db - target));
                    if self.env_db < dual_target {
                        self.env_db = dual_target;
                    }
                }
            }
            ReleaseMode::ProgramDependent => {
                let depth_factor = clamp_f64(self.env_db / 12.0, 0.0, 1.0);
                let adapted_ms = clamp_f64(
                    self.release_ms
                        * lerp_f64(0.65, 2.6, depth_factor * 0.65 + self.slow_weight * 0.35),
                    MIN_RELEASE_MS,
                    MAX_RELEASE_MS,
                );
                self.effective_release_ms = adapted_ms;
                if target >= self.env_db {
                    self.env_db = target + self.attack_coeff * (self.env_db - target);
                    self.hold_counter = self.hold_samples;
                } else if self.hold_counter > 0 {
                    self.hold_counter -= 1;
                } else {
                    let coeff = ms_to_coeff(adapted_ms, self.sample_rate_hz);
                    self.env_db = target + coeff * (self.env_db - target);
                }
            }
        }
        self.env_db = clamp_f64(self.env_db, 0.0, MAX_RANGE_DB);
        self.env_db
    }

    pub fn current_gr_db(&self) -> f64 {
        self.env_db
    }

    pub fn effective_release_ms(&self) -> f64 {
        self.effective_release_ms
    }

    pub fn slow_weight(&self) -> f64 {
        self.slow_weight
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelDetectorState {
    rms_energy: f64,
    rms_coeff: f64,
}

impl ChannelDetectorState {
    fn new(rms_window_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            rms_energy: 0.0,
            rms_coeff: ms_to_coeff(rms_window_ms, sample_rate_hz),
        }
    }

    fn update_coeff(&mut self, rms_window_ms: f64, sample_rate_hz: f64) {
        self.rms_coeff = ms_to_coeff(rms_window_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.rms_energy = 0.0;
    }

    #[inline]
    fn detect_linear(&mut self, sample: f64, mode: DetectorMode) -> f64 {
        let abs_val = abs_f64(sanitize_f64(sample));
        let sq = abs_val * abs_val;
        self.rms_energy = sanitize_f64(sq + self.rms_coeff * (self.rms_energy - sq));
        let rms_val = sqrt_f64(max_f64(self.rms_energy, 0.0));
        match mode {
            DetectorMode::Peak => abs_val,
            DetectorMode::Rms => rms_val,
            DetectorMode::HybridPeakRms => abs_val * 0.55 + rms_val * 0.45,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoDetectorBank {
    hpf_l: SidechainBiquadHpf,
    hpf_r: SidechainBiquadHpf,
    det_l: ChannelDetectorState,
    det_r: ChannelDetectorState,
    last_sc_l: f64,
    last_sc_r: f64,
}

impl StereoDetectorBank {
    fn new(config: &VcaBusGlueConfig) -> Self {
        Self {
            hpf_l: SidechainBiquadHpf::new(
                config.sidechain_hpf_hz,
                config.sidechain_hpf_q,
                config.sidechain_hpf_slope,
                config.sample_rate_hz,
            ),
            hpf_r: SidechainBiquadHpf::new(
                config.sidechain_hpf_hz,
                config.sidechain_hpf_q,
                config.sidechain_hpf_slope,
                config.sample_rate_hz,
            ),
            det_l: ChannelDetectorState::new(config.rms_window_ms, config.sample_rate_hz),
            det_r: ChannelDetectorState::new(config.rms_window_ms, config.sample_rate_hz),
            last_sc_l: 0.0,
            last_sc_r: 0.0,
        }
    }

    fn update(&mut self, config: &VcaBusGlueConfig) {
        self.hpf_l.update_coeffs(
            config.sidechain_hpf_hz,
            config.sidechain_hpf_q,
            config.sidechain_hpf_slope,
            config.sample_rate_hz,
        );
        self.hpf_r.update_coeffs(
            config.sidechain_hpf_hz,
            config.sidechain_hpf_q,
            config.sidechain_hpf_slope,
            config.sample_rate_hz,
        );
        self.det_l
            .update_coeff(config.rms_window_ms, config.sample_rate_hz);
        self.det_r
            .update_coeff(config.rms_window_ms, config.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.det_l.reset();
        self.det_r.reset();
        self.last_sc_l = 0.0;
        self.last_sc_r = 0.0;
    }

    #[inline]
    fn compute_linked_detector_db(
        &mut self,
        in_l: f64,
        in_r: f64,
        ext_l: f64,
        ext_r: f64,
        config: &VcaBusGlueConfig,
        sc_trim_lin: f64,
    ) -> (f64, f64) {
        let (raw_sc_l, raw_sc_r) = match config.sidechain_source {
            SidechainSource::Internal => (in_l, in_r),
            SidechainSource::External => (ext_l, ext_r),
            SidechainSource::MidOnly => {
                let mid = (in_l + in_r) * INV_SQRT2_F64;
                (mid, mid)
            }
            SidechainSource::SideOnly => {
                let side = (in_l - in_r) * INV_SQRT2_F64;
                (side, side)
            }
        };
        let sc_l = self.hpf_l.process_sample(raw_sc_l) * sc_trim_lin;
        let sc_r = self.hpf_r.process_sample(raw_sc_r) * sc_trim_lin;
        self.last_sc_l = sc_l;
        self.last_sc_r = sc_r;

        let level_l = self.det_l.detect_linear(sc_l, config.detector_mode);
        let level_r = self.det_r.detect_linear(sc_r, config.detector_mode);
        let link_w = clamp_f64(config.stereo_link, MIN_STEREO_LINK, MAX_STEREO_LINK);
        let linked_ref = match config.stereo_link_mode {
            StereoLinkMode::Independent => return (lin_to_db(level_l), lin_to_db(level_r)),
            StereoLinkMode::MaxPeak => max_f64(level_l, level_r),
            StereoLinkMode::EnergySum => {
                sqrt_f64(max_f64(0.5 * (level_l * level_l + level_r * level_r), 0.0))
            }
            StereoLinkMode::WeightedBlend => 0.5 * (level_l + level_r),
        };
        let eff_l = lerp_f64(level_l, linked_ref, link_w);
        let eff_r = lerp_f64(level_r, linked_ref, link_w);
        (lin_to_db(eff_l), lin_to_db(eff_r))
    }
}

#[inline]
pub fn equal_power_blend_gains(mix: f64, curve: BlendCurve) -> (f64, f64) {
    let m = clamp_f64(mix, MIN_MIX, MAX_MIX);
    match curve {
        BlendCurve::Linear => (1.0 - m, m),
        BlendCurve::EqualPower => {
            let (wet_g, dry_g) = sin_cos_f64(m * HALF_PI_F64);
            (max_f64(dry_g, 0.0), max_f64(wet_g, 0.0))
        }
        BlendCurve::ConstantAmplitude => {
            let dry = sqrt_f64(max_f64(1.0 - m, 0.0));
            let wet = sqrt_f64(max_f64(m, 0.0));
            let norm = max_f64(dry + wet, 1.0);
            (dry / norm, wet / norm)
        }
    }
}

#[inline]
fn apply_saturation_stage(sample: f64, stage: SaturationStage) -> f64 {
    let x = sanitize_f64(sample);
    match stage {
        SaturationStage::Bypass | SaturationStage::CleanVca => {
            clamp_f64(x, -HARD_CLIP_CEIL, HARD_CLIP_CEIL)
        }
        SaturationStage::WarmTransformer => {
            let norm = tanh_f64(TRANSFORMER_DRIVE);
            let inv = if abs_f64(norm) > EPSILON_F64 {
                1.0 / norm
            } else {
                1.0
            };
            clamp_f64(
                tanh_f64(x * TRANSFORMER_DRIVE) * inv,
                -HARD_CLIP_CEIL,
                HARD_CLIP_CEIL,
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaBusGlueTelemetry {
    pub input_peak_l_db: f64,
    pub input_peak_r_db: f64,
    pub output_peak_l_db: f64,
    pub output_peak_r_db: f64,
    pub sidechain_peak_l_db: f64,
    pub sidechain_peak_r_db: f64,
    pub gr_instant_l_db: f64,
    pub gr_instant_r_db: f64,
    pub gr_max_hold_db: f64,
    pub effective_release_l_ms: f64,
    pub effective_release_r_ms: f64,
    pub auto_release_slow_weight_l: f64,
    pub auto_release_slow_weight_r: f64,
    pub rms_in_l_db: f64,
    pub rms_in_r_db: f64,
    pub rms_out_l_db: f64,
    pub rms_out_r_db: f64,
    pub makeup_applied_db: f64,
    pub crest_factor_in_db: f64,
    pub crest_factor_out_db: f64,
    pub dry_wet_mix: f64,
    pub stereo_link_amount: f64,
    pub frames_processed: u64,
    pub clip_events: u64,
    pub nan_sanitized_events: u64,
}

impl Default for VcaBusGlueTelemetry {
    fn default() -> Self {
        Self {
            input_peak_l_db: METER_MIN_DB,
            input_peak_r_db: METER_MIN_DB,
            output_peak_l_db: METER_MIN_DB,
            output_peak_r_db: METER_MIN_DB,
            sidechain_peak_l_db: METER_MIN_DB,
            sidechain_peak_r_db: METER_MIN_DB,
            gr_instant_l_db: 0.0,
            gr_instant_r_db: 0.0,
            gr_max_hold_db: 0.0,
            effective_release_l_ms: DEFAULT_RELEASE_MS,
            effective_release_r_ms: DEFAULT_RELEASE_MS,
            auto_release_slow_weight_l: 0.0,
            auto_release_slow_weight_r: 0.0,
            rms_in_l_db: METER_MIN_DB,
            rms_in_r_db: METER_MIN_DB,
            rms_out_l_db: METER_MIN_DB,
            rms_out_r_db: METER_MIN_DB,
            makeup_applied_db: 0.0,
            crest_factor_in_db: 0.0,
            crest_factor_out_db: 0.0,
            dry_wet_mix: DEFAULT_MIX,
            stereo_link_amount: DEFAULT_STEREO_LINK,
            frames_processed: 0,
            clip_events: 0,
            nan_sanitized_events: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MeterBallistics {
    in_peak_l: f64,
    in_peak_r: f64,
    out_peak_l: f64,
    out_peak_r: f64,
    sc_peak_l: f64,
    sc_peak_r: f64,
    in_sq_l: f64,
    in_sq_r: f64,
    out_sq_l: f64,
    out_sq_r: f64,
    gr_hold_db: f64,
    decay_coeff: f64,
    rms_coeff: f64,
}

impl MeterBallistics {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            in_peak_l: 0.0,
            in_peak_r: 0.0,
            out_peak_l: 0.0,
            out_peak_r: 0.0,
            sc_peak_l: 0.0,
            sc_peak_r: 0.0,
            in_sq_l: 0.0,
            in_sq_r: 0.0,
            out_sq_l: 0.0,
            out_sq_r: 0.0,
            gr_hold_db: 0.0,
            decay_coeff: ms_to_coeff(METER_DECAY_MS, sample_rate_hz),
            rms_coeff: ms_to_coeff(120.0, sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.decay_coeff = ms_to_coeff(METER_DECAY_MS, sample_rate_hz);
        self.rms_coeff = ms_to_coeff(120.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.in_peak_l = 0.0;
        self.in_peak_r = 0.0;
        self.out_peak_l = 0.0;
        self.out_peak_r = 0.0;
        self.sc_peak_l = 0.0;
        self.sc_peak_r = 0.0;
        self.in_sq_l = 0.0;
        self.in_sq_r = 0.0;
        self.out_sq_l = 0.0;
        self.out_sq_r = 0.0;
        self.gr_hold_db = 0.0;
    }

    #[inline]
    fn observe(
        &mut self,
        in_l: f64,
        in_r: f64,
        out_l: f64,
        out_r: f64,
        sc_l: f64,
        sc_r: f64,
        gr_l_db: f64,
        gr_r_db: f64,
    ) {
        let ail = abs_f64(in_l);
        let air = abs_f64(in_r);
        let aol = abs_f64(out_l);
        let aor = abs_f64(out_r);
        let asl = abs_f64(sc_l);
        let asr = abs_f64(sc_r);

        self.in_peak_l = max_f64(ail, self.in_peak_l * self.decay_coeff);
        self.in_peak_r = max_f64(air, self.in_peak_r * self.decay_coeff);
        self.out_peak_l = max_f64(aol, self.out_peak_l * self.decay_coeff);
        self.out_peak_r = max_f64(aor, self.out_peak_r * self.decay_coeff);
        self.sc_peak_l = max_f64(asl, self.sc_peak_l * self.decay_coeff);
        self.sc_peak_r = max_f64(asr, self.sc_peak_r * self.decay_coeff);

        self.in_sq_l = sanitize_f64(ail * ail + self.rms_coeff * (self.in_sq_l - ail * ail));
        self.in_sq_r = sanitize_f64(air * air + self.rms_coeff * (self.in_sq_r - air * air));
        self.out_sq_l = sanitize_f64(aol * aol + self.rms_coeff * (self.out_sq_l - aol * aol));
        self.out_sq_r = sanitize_f64(aor * aor + self.rms_coeff * (self.out_sq_r - aor * aor));

        let peak_gr = max_f64(gr_l_db, gr_r_db);
        if peak_gr > self.gr_hold_db {
            self.gr_hold_db = peak_gr;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaBusGlueSnapshot {
    pub config: VcaBusGlueConfig,
    pub checksum: u64,
}

impl VcaBusGlueSnapshot {
    pub fn from_config(config: VcaBusGlueConfig) -> Self {
        let checksum = config.snapshot_checksum();
        Self { config, checksum }
    }

    pub fn verify(&self) -> Result<(), VcaBusGlueError> {
        self.config.validate()?;
        if self.config.snapshot_checksum() != self.checksum {
            return Err(VcaBusGlueError::SnapshotChecksumMismatch);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DspHealthReport {
    pub finite_state: bool,
    pub zero_clip_events: bool,
    pub zero_nan_events: bool,
    pub config_valid: bool,
    pub frames_processed: u64,
}

impl DspHealthReport {
    pub fn is_healthy(&self) -> bool {
        self.finite_state && self.config_valid && self.zero_nan_events
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VcaBusGlueCompressorDsp {
    config: VcaBusGlueConfig,
    gain_computer: VcaGainComputer,
    detector_bank: StereoDetectorBank,
    env_l: AutoReleaseEnvelope,
    env_r: AutoReleaseEnvelope,
    makeup_smooth: SmoothParam,
    mix_smooth: SmoothParam,
    sc_trim_smooth: SmoothParam,
    meters: MeterBallistics,
    frames_processed: u64,
    clip_events: u64,
    nan_sanitized_events: u64,
}

impl VcaBusGlueCompressorDsp {
    pub fn new(config: VcaBusGlueConfig) -> Result<Self, VcaBusGlueError> {
        config.validate()?;
        let makeup_lin = db_to_lin(config.effective_makeup_db());
        let sc_trim_lin = db_to_lin(config.sidechain_trim_db);
        Ok(Self {
            gain_computer: VcaGainComputer::new(&config),
            detector_bank: StereoDetectorBank::new(&config),
            env_l: AutoReleaseEnvelope::new(&config),
            env_r: AutoReleaseEnvelope::new(&config),
            makeup_smooth: SmoothParam::new(makeup_lin, PARAM_SMOOTH_MS, config.sample_rate_hz),
            mix_smooth: SmoothParam::new(config.mix, PARAM_SMOOTH_MS, config.sample_rate_hz),
            sc_trim_smooth: SmoothParam::new(sc_trim_lin, PARAM_SMOOTH_MS, config.sample_rate_hz),
            meters: MeterBallistics::new(config.sample_rate_hz),
            config,
            frames_processed: 0,
            clip_events: 0,
            nan_sanitized_events: 0,
        })
    }

    pub fn with_preset(preset: GluePreset, sample_rate_hz: f64) -> Result<Self, VcaBusGlueError> {
        let config = VcaBusGlueConfig::from_preset(preset, sample_rate_hz);
        Self::new(config)
    }

    pub fn config(&self) -> &VcaBusGlueConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: VcaBusGlueConfig) -> Result<(), VcaBusGlueError> {
        config.validate()?;
        self.config = config;
        self.sync_internal_params();
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: GluePreset) -> Result<(), VcaBusGlueError> {
        let next = VcaBusGlueConfig::from_preset(preset, self.config.sample_rate_hz);
        self.set_config(next)
    }

    fn sync_internal_params(&mut self) {
        self.gain_computer.update(&self.config);
        self.detector_bank.update(&self.config);
        self.env_l.update(&self.config);
        self.env_r.update(&self.config);
        self.makeup_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, self.config.sample_rate_hz);
        self.makeup_smooth
            .set_target(db_to_lin(self.config.effective_makeup_db()));
        self.mix_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, self.config.sample_rate_hz);
        self.mix_smooth.set_target(self.config.mix);
        self.sc_trim_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, self.config.sample_rate_hz);
        self.sc_trim_smooth
            .set_target(db_to_lin(self.config.sidechain_trim_db));
        self.meters.set_sample_rate(self.config.sample_rate_hz);
    }

    pub fn set_threshold_db(&mut self, threshold_db: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.threshold_db = threshold_db;
        self.set_config(next)
    }

    pub fn set_ratio(&mut self, ratio: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.ratio = ratio;
        self.set_config(next)
    }

    pub fn set_knee_db(&mut self, knee_db: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.knee_db = knee_db;
        self.set_config(next)
    }

    pub fn set_attack_ms(&mut self, attack_ms: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.attack_ms = attack_ms;
        self.set_config(next)
    }

    pub fn set_release_ms(&mut self, release_ms: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.release_ms = release_ms;
        self.set_config(next)
    }

    pub fn set_release_mode(&mut self, mode: ReleaseMode) {
        self.config.release_mode = mode;
        self.env_l.update(&self.config);
        self.env_r.update(&self.config);
    }

    pub fn set_auto_release_times(
        &mut self,
        fast_ms: f64,
        slow_ms: f64,
    ) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.auto_release_fast_ms = fast_ms;
        next.auto_release_slow_ms = slow_ms;
        self.set_config(next)
    }

    pub fn set_makeup_db(&mut self, makeup_db: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.makeup_db = makeup_db;
        self.set_config(next)
    }

    pub fn set_auto_makeup(&mut self, enabled: bool) {
        self.config.auto_makeup = enabled;
        self.makeup_smooth
            .set_target(db_to_lin(self.config.effective_makeup_db()));
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.mix = mix;
        self.set_config(next)
    }

    pub fn set_blend_curve(&mut self, curve: BlendCurve) {
        self.config.blend_curve = curve;
    }

    pub fn set_stereo_link(
        &mut self,
        link: f64,
        mode: StereoLinkMode,
    ) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.stereo_link = link;
        next.stereo_link_mode = mode;
        self.set_config(next)
    }

    pub fn set_sidechain_hpf(
        &mut self,
        cutoff_hz: f64,
        q: f64,
        slope: SidechainHpfSlope,
    ) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.sidechain_hpf_hz = cutoff_hz;
        next.sidechain_hpf_q = q;
        next.sidechain_hpf_slope = slope;
        self.set_config(next)
    }

    pub fn set_sidechain_source(&mut self, source: SidechainSource) {
        self.config.sidechain_source = source;
    }

    pub fn set_sidechain_trim_db(&mut self, trim_db: f64) -> Result<(), VcaBusGlueError> {
        let mut next = self.config;
        next.sidechain_trim_db = trim_db;
        self.set_config(next)
    }

    pub fn set_detector_mode(&mut self, mode: DetectorMode) {
        self.config.detector_mode = mode;
    }

    pub fn set_saturation_stage(&mut self, stage: SaturationStage) {
        self.config.saturation_stage = stage;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_smoothers(&mut self) {
        self.makeup_smooth
            .snap(db_to_lin(self.config.effective_makeup_db()));
        self.mix_smooth.snap(self.config.mix);
        self.sc_trim_smooth
            .snap(db_to_lin(self.config.sidechain_trim_db));
    }

    pub fn reset(&mut self) {
        self.detector_bank.reset();
        self.env_l.reset();
        self.env_r.reset();
        self.meters.reset();
        self.snap_smoothers();
        self.frames_processed = 0;
        self.clip_events = 0;
        self.nan_sanitized_events = 0;
    }

    pub fn reset_meters(&mut self) {
        self.meters.reset();
        self.clip_events = 0;
        self.nan_sanitized_events = 0;
    }

    #[inline]
    pub fn process_sample_f64(
        &mut self,
        left: f64,
        right: f64,
        ext_left: f64,
        ext_right: f64,
    ) -> (f64, f64) {
        let in_l = sanitize_with_count(left, &mut self.nan_sanitized_events);
        let in_r = sanitize_with_count(right, &mut self.nan_sanitized_events);
        let ex_l = sanitize_with_count(ext_left, &mut self.nan_sanitized_events);
        let ex_r = sanitize_with_count(ext_right, &mut self.nan_sanitized_events);

        let makeup_lin = self.makeup_smooth.next();
        let mix_val = clamp_f64(self.mix_smooth.next(), MIN_MIX, MAX_MIX);
        let sc_trim_lin = self.sc_trim_smooth.next();

        if self.config.bypass {
            self.meters
                .observe(in_l, in_r, in_l, in_r, 0.0, 0.0, 0.0, 0.0);
            self.frames_processed = self.frames_processed.saturating_add(1);
            return (in_l, in_r);
        }

        let (det_l_db, det_r_db) = self.detector_bank.compute_linked_detector_db(
            in_l,
            in_r,
            ex_l,
            ex_r,
            &self.config,
            sc_trim_lin,
        );

        let target_gr_l = self.gain_computer.compute_gain_reduction_db(det_l_db);
        let target_gr_r = self.gain_computer.compute_gain_reduction_db(det_r_db);
        let gr_l_db = self.env_l.step(target_gr_l);
        let gr_r_db = self.env_r.step(target_gr_r);

        let gain_l = db_to_lin(-gr_l_db) * makeup_lin;
        let gain_r = db_to_lin(-gr_r_db) * makeup_lin;

        let wet_l = apply_saturation_stage(in_l * gain_l, self.config.saturation_stage);
        let wet_r = apply_saturation_stage(in_r * gain_r, self.config.saturation_stage);

        let (dry_g, wet_g) = equal_power_blend_gains(mix_val, self.config.blend_curve);
        let mut out_l = sanitize_f64(in_l * dry_g + wet_l * wet_g);
        let mut out_r = sanitize_f64(in_r * dry_g + wet_r * wet_g);

        if abs_f64(out_l) > 1.0 || abs_f64(out_r) > 1.0 {
            self.clip_events = self.clip_events.saturating_add(1);
        }
        out_l = clamp_f64(out_l, -HARD_CLIP_CEIL, HARD_CLIP_CEIL);
        out_r = clamp_f64(out_r, -HARD_CLIP_CEIL, HARD_CLIP_CEIL);

        self.meters.observe(
            in_l,
            in_r,
            out_l,
            out_r,
            self.detector_bank.last_sc_l,
            self.detector_bank.last_sc_r,
            gr_l_db,
            gr_r_db,
        );
        self.frames_processed = self.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) =
            self.process_sample_f64(left as f64, right as f64, left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    #[inline]
    pub fn process_sample_stereo_ext(
        &mut self,
        left: f32,
        right: f32,
        ext_left: f32,
        ext_right: f32,
    ) -> (f32, f32) {
        let (out_l, out_r) =
            self.process_sample_f64(left as f64, right as f64, ext_left as f64, ext_right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<VcaBusGlueTelemetry, VcaBusGlueError> {
        if left.len() != right.len() {
            return Err(VcaBusGlueError::BlockLengthMismatch);
        }
        if left.len() > MAX_BLOCK_FRAMES {
            return Err(VcaBusGlueError::BlockTooLarge);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_block_stereo_ext(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        ext_left: &[f32],
        ext_right: &[f32],
    ) -> Result<VcaBusGlueTelemetry, VcaBusGlueError> {
        let n = left.len();
        if right.len() != n || ext_left.len() != n || ext_right.len() != n {
            return Err(VcaBusGlueError::BlockLengthMismatch);
        }
        if n > MAX_BLOCK_FRAMES {
            return Err(VcaBusGlueError::BlockTooLarge);
        }
        let mut idx = 0usize;
        while idx < n {
            let (out_l, out_r) = self.process_sample_stereo_ext(
                left[idx],
                right[idx],
                ext_left[idx],
                ext_right[idx],
            );
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_block_interleaved(
        &mut self,
        buf: &mut [f32],
    ) -> Result<VcaBusGlueTelemetry, VcaBusGlueError> {
        if buf.len() % 2 != 0 {
            return Err(VcaBusGlueError::InterleavedOddLength);
        }
        let frames = buf.len() / 2;
        if frames > MAX_BLOCK_FRAMES {
            return Err(VcaBusGlueError::BlockTooLarge);
        }
        let mut frame = 0usize;
        while frame < frames {
            let base = frame * 2;
            let (out_l, out_r) = self.process_sample_stereo(buf[base], buf[base + 1]);
            buf[base] = out_l;
            buf[base + 1] = out_r;
            frame += 1;
        }
        Ok(self.telemetry())
    }

    pub fn transfer_curve_point_db(&self, input_db: f64) -> f64 {
        self.gain_computer.transfer_output_db(input_db)
    }

    pub fn transfer_curve_table(
        &self,
        inputs_db: &[f64],
        outputs_db: &mut [f64],
    ) -> Result<(), VcaBusGlueError> {
        if inputs_db.len() != outputs_db.len() {
            return Err(VcaBusGlueError::OutputBufferMismatch);
        }
        let mut idx = 0usize;
        while idx < inputs_db.len() {
            if !is_finite_f64(inputs_db[idx]) {
                return Err(VcaBusGlueError::NonFiniteTransferInput);
            }
            outputs_db[idx] = self.transfer_curve_point_db(inputs_db[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn sidechain_hpf_response_db(&self, freq_hz: f64) -> f64 {
        self.detector_bank.hpf_l.magnitude_response_db(freq_hz)
    }

    pub fn snapshot(&self) -> VcaBusGlueSnapshot {
        VcaBusGlueSnapshot::from_config(self.config)
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &VcaBusGlueSnapshot,
    ) -> Result<(), VcaBusGlueError> {
        snapshot.verify()?;
        self.set_config(snapshot.config)
    }

    pub fn telemetry(&self) -> VcaBusGlueTelemetry {
        let rms_in_l = lin_to_db_meter(sqrt_f64(max_f64(self.meters.in_sq_l, 0.0)));
        let rms_in_r = lin_to_db_meter(sqrt_f64(max_f64(self.meters.in_sq_r, 0.0)));
        let rms_out_l = lin_to_db_meter(sqrt_f64(max_f64(self.meters.out_sq_l, 0.0)));
        let rms_out_r = lin_to_db_meter(sqrt_f64(max_f64(self.meters.out_sq_r, 0.0)));
        let in_pk_l = lin_to_db_meter(self.meters.in_peak_l);
        let in_pk_r = lin_to_db_meter(self.meters.in_peak_r);
        let out_pk_l = lin_to_db_meter(self.meters.out_peak_l);
        let out_pk_r = lin_to_db_meter(self.meters.out_peak_r);
        let crest_in = max_f64(max_f64(in_pk_l, in_pk_r) - max_f64(rms_in_l, rms_in_r), 0.0);
        let crest_out = max_f64(
            max_f64(out_pk_l, out_pk_r) - max_f64(rms_out_l, rms_out_r),
            0.0,
        );
        VcaBusGlueTelemetry {
            input_peak_l_db: in_pk_l,
            input_peak_r_db: in_pk_r,
            output_peak_l_db: out_pk_l,
            output_peak_r_db: out_pk_r,
            sidechain_peak_l_db: lin_to_db_meter(self.meters.sc_peak_l),
            sidechain_peak_r_db: lin_to_db_meter(self.meters.sc_peak_r),
            gr_instant_l_db: self.env_l.current_gr_db(),
            gr_instant_r_db: self.env_r.current_gr_db(),
            gr_max_hold_db: self.meters.gr_hold_db,
            effective_release_l_ms: self.env_l.effective_release_ms(),
            effective_release_r_ms: self.env_r.effective_release_ms(),
            auto_release_slow_weight_l: self.env_l.slow_weight(),
            auto_release_slow_weight_r: self.env_r.slow_weight(),
            rms_in_l_db: rms_in_l,
            rms_in_r_db: rms_in_r,
            rms_out_l_db: rms_out_l,
            rms_out_r_db: rms_out_r,
            makeup_applied_db: self.config.effective_makeup_db(),
            crest_factor_in_db: crest_in,
            crest_factor_out_db: crest_out,
            dry_wet_mix: self.config.mix,
            stereo_link_amount: self.config.stereo_link,
            frames_processed: self.frames_processed,
            clip_events: self.clip_events,
            nan_sanitized_events: self.nan_sanitized_events,
        }
    }

    pub fn audit_health(&self) -> DspHealthReport {
        let finite_state = is_finite_f64(self.env_l.current_gr_db())
            && is_finite_f64(self.env_r.current_gr_db())
            && is_finite_f64(self.meters.in_peak_l)
            && is_finite_f64(self.meters.out_peak_l)
            && is_finite_f64(self.makeup_smooth.current)
            && is_finite_f64(self.mix_smooth.current);
        DspHealthReport {
            finite_state,
            zero_clip_events: self.clip_events == 0,
            zero_nan_events: self.nan_sanitized_events == 0,
            config_valid: self.config.validate().is_ok(),
            frames_processed: self.frames_processed,
        }
    }
}

#[cfg(test)]
mod tests;
