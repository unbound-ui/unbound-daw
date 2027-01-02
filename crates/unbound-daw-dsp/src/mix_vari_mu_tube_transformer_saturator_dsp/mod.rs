#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f32 = 3.14159265358979323846_f32;
const TAU: f32 = 6.28318530717958647692_f32;
const LN2: f32 = 0.69314718055994530942_f32;
const LN10: f32 = 2.30258509299404568402_f32;
const LOG2_E: f32 = 1.44269504088896340736_f32;
const INV_LN10: f32 = 0.43429448190325182765_f32;
const HALF_SQRT2: f32 = 0.70710678118654752440_f32;
const TINY_EPS: f32 = 1.0e-12_f32;
const DENORMAL_GUARD: f32 = 1.0e-20_f32;
const DB_FLOOR: f32 = -120.0_f32;
const MIN_SAMPLE_RATE: f32 = 8000.0_f32;
const MAX_SAMPLE_RATE: f32 = 384000.0_f32;
const MAX_BLOCK_SAMPLES: usize = 65536;
const MIN_GAIN_DB: f32 = -36.0_f32;
const MAX_GAIN_DB: f32 = 36.0_f32;
const MIN_THRESHOLD_DB: f32 = -60.0_f32;
const MAX_THRESHOLD_DB: f32 = 0.0_f32;
const MIN_RATIO: f32 = 1.0_f32;
const MAX_RATIO: f32 = 20.0_f32;
const MIN_KNEE_DB: f32 = 0.5_f32;
const MAX_KNEE_DB: f32 = 36.0_f32;
const MIN_BIAS_VOLTS: f32 = -12.0_f32;
const MAX_BIAS_VOLTS: f32 = -0.5_f32;
const MIN_SIDECHAIN_HPF_HZ: f32 = 20.0_f32;
const MAX_SIDECHAIN_HPF_HZ: f32 = 400.0_f32;
const MIN_CORE_CUTOFF_HZ: f32 = 18.0_f32;
const MAX_CORE_CUTOFF_HZ: f32 = 220.0_f32;
const MAX_STEREO_WIDTH: f32 = 2.5_f32;
const MAX_HEADROOM_DB: f32 = 24.0_f32;
const MIN_HEADROOM_DB: f32 = 0.0_f32;
const DC_BLOCK_CUTOFF_HZ: f32 = 8.0_f32;

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0_f32 { -x } else { x }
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
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a <= b { a } else { b }
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_GUARD {
        0.0_f32
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() {
        flush_denormal(clamp_f32(x, -16.0_f32, 16.0_f32))
    } else {
        0.0_f32
    }
}

#[inline]
fn copysign_f32(mag: f32, sign: f32) -> f32 {
    let m = abs_f32(mag);
    if sign < 0.0_f32 { -m } else { m }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let fi = i as f32;
    if fi > x { fi - 1.0_f32 } else { fi }
}

#[inline]
fn round_to_i32(x: f32) -> i32 {
    if x >= 0.0_f32 {
        (x + 0.5_f32) as i32
    } else {
        (x - 0.5_f32) as i32
    }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0_f32 {
        return 0.0_f32;
    }
    let bits = x.to_bits();
    let approx = f32::from_bits(0x1fbd_1df5_u32.wrapping_add(bits >> 1));
    let mut y = if approx.is_finite() && approx > 0.0_f32 {
        approx
    } else {
        1.0_f32
    };
    y = 0.5_f32 * (y + x / y);
    y = 0.5_f32 * (y + x / y);
    y = 0.5_f32 * (y + x / y);
    y
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0_f32 { f32::MAX } else { 0.0_f32 };
    }
    let xc = clamp_f32(x, -87.0_f32, 88.0_f32);
    let k = round_to_i32(xc * LOG2_E);
    let r = xc - (k as f32) * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0_f32
        + r
        + r2 * 0.5_f32
        + r3 * 0.16666667_f32
        + r4 * 0.041666668_f32
        + r5 * 0.008333334_f32
        + r6 * 0.0013888889_f32;
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0_f32 {
        return -87.0_f32;
    }
    let bits = x.to_bits();
    let e = ((bits >> 23) as i32) - 127;
    let m_bits = (bits & 0x007f_ffff_u32) | 0x3f80_0000_u32;
    let m = f32::from_bits(m_bits);
    let t = (m - 1.0_f32) / (m + 1.0_f32);
    let t2 = t * t;
    let series = t
        * (2.0_f32
            + t2 * (0.6666667_f32 + t2 * (0.4_f32 + t2 * (0.2857143_f32 + t2 * 0.22222222_f32))));
    (e as f32) * LN2 + series
}

fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN10
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN10)
}

fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0_f32 { 1.0_f32 } else { -1.0_f32 };
    }
    if x > 4.5_f32 {
        return 1.0_f32;
    }
    if x < -4.5_f32 {
        return -1.0_f32;
    }
    let x2 = x * x;
    let num = x * (135135.0_f32 + x2 * (17325.0_f32 + x2 * (378.0_f32 + x2)));
    let den = 135135.0_f32 + x2 * (62370.0_f32 + x2 * (3150.0_f32 + x2 * 28.0_f32));
    if abs_f32(den) < TINY_EPS {
        copysign_f32(1.0_f32, x)
    } else {
        clamp_f32(num / den, -1.0_f32, 1.0_f32)
    }
}

fn sin_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0_f32;
    }
    let turns = floor_f32((x + PI) / TAU);
    let mut r = x - turns * TAU;
    if r > 0.5_f32 * PI {
        r = PI - r;
    } else if r < -0.5_f32 * PI {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0_f32
        - r2 * (0.16666667_f32
            - r2 * (0.008333334_f32 - r2 * (0.0001984127_f32 - r2 * 0.000002755732_f32))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + 0.5_f32 * PI)
}

#[inline]
fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() || db <= DB_FLOOR {
        0.0_f32
    } else {
        pow10_f32(clamp_f32(db, DB_FLOOR, 60.0_f32) * 0.05_f32)
    }
}

#[inline]
fn lin_to_db(lin: f32) -> f32 {
    let a = abs_f32(lin);
    if !a.is_finite() || a <= 1.0e-6_f32 {
        DB_FLOOR
    } else {
        clamp_f32(20.0_f32 * log10_f32(a), DB_FLOOR, 60.0_f32)
    }
}

#[inline]
fn one_pole_coeff_hz(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let wc = clamp_f32(cutoff_hz, 0.5_f32, 0.45_f32 * sample_rate_hz);
    1.0_f32 - exp_f32(-TAU * wc / max_f32(sample_rate_hz, MIN_SAMPLE_RATE))
}

#[inline]
fn one_pole_coeff_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let clamped_ms = max_f32(time_ms, 0.05_f32);
    let tau_s = clamped_ms * 0.001_f32;
    let sr = max_f32(sample_rate_hz, MIN_SAMPLE_RATE);
    1.0_f32 - exp_f32(-1.0_f32 / (tau_s * sr))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariMuError {
    InvalidSampleRate,
    InvalidInputGain,
    InvalidOutputGain,
    InvalidThreshold,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidBiasVoltage,
    InvalidSidechainHpf,
    InvalidSidechainBalance,
    InvalidDryWet,
    InvalidTransformerDrive,
    InvalidCoreSaturation,
    InvalidCoreFluxCutoff,
    InvalidCoreHysteresis,
    InvalidStereoWidth,
    InvalidHeadroom,
    BufferLengthMismatch,
    EmptyBlock,
    BlockTooLarge,
    NonFiniteSample,
    InvalidOversampleFactor,
}

impl VariMuError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效",
            Self::InvalidInputGain => "输入增益越界",
            Self::InvalidOutputGain => "输出增益越界",
            Self::InvalidThreshold => "压缩阈值越界",
            Self::InvalidRatio => "压缩比率越界",
            Self::InvalidKneeWidth => "软拐点宽度越界",
            Self::InvalidBiasVoltage => "栅极偏置电压越界",
            Self::InvalidSidechainHpf => "侧链高通频率越界",
            Self::InvalidSidechainBalance => "侧链声道平衡越界",
            Self::InvalidDryWet => "干湿混合比例越界",
            Self::InvalidTransformerDrive => "变压器激励越界",
            Self::InvalidCoreSaturation => "铁芯饱和度越界",
            Self::InvalidCoreFluxCutoff => "铁芯磁通截止频率越界",
            Self::InvalidCoreHysteresis => "铁芯磁滞强度越界",
            Self::InvalidStereoWidth => "立体声宽度越界",
            Self::InvalidHeadroom => "参考余量越界",
            Self::BufferLengthMismatch => "缓冲长度不一致",
            Self::EmptyBlock => "音频块为空",
            Self::BlockTooLarge => "音频块超长",
            Self::NonFiniteSample => "存在非有限采样值",
            Self::InvalidOversampleFactor => "过采样倍率无效",
        }
    }

    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须位于 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidInputGain => "输入增益必须位于 -36 dB 至 +36 dB 之间。",
            Self::InvalidOutputGain => "输出增益必须位于 -36 dB 至 +36 dB 之间。",
            Self::InvalidThreshold => "压缩阈值必须位于 -60 dB 至 0 dB 之间。",
            Self::InvalidRatio => "可变跨导最大压缩比必须位于 1.0 至 20.0 之间。",
            Self::InvalidKneeWidth => "渐进软拐点宽度必须位于 0.5 dB 至 36.0 dB 之间。",
            Self::InvalidBiasVoltage => "电子管栅极偏置电压必须位于 -12.0 V 至 -0.5 V 之间。",
            Self::InvalidSidechainHpf => "侧链高通频率必须位于 20 Hz 至 400 Hz 之间。",
            Self::InvalidSidechainBalance => "侧链左右平衡必须位于 -1.0 至 +1.0 之间。",
            Self::InvalidDryWet => "干湿混合比例必须位于 0.0 至 1.0 之间。",
            Self::InvalidTransformerDrive => "输出变压器激励增益必须位于 -12 dB 至 +24 dB 之间。",
            Self::InvalidCoreSaturation => "铁芯低频饱和强度必须位于 0.0 至 1.0 之间。",
            Self::InvalidCoreFluxCutoff => "铁芯磁通饱和截止频率必须位于 18 Hz 至 220 Hz 之间。",
            Self::InvalidCoreHysteresis => "铁芯磁滞记忆系数必须位于 0.0 至 1.0 之间。",
            Self::InvalidStereoWidth => "立体声宽度系数必须位于 0.0 至 2.5 之间。",
            Self::InvalidHeadroom => "工作参考余量必须位于 0 dB 至 24 dB 之间。",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致，或交错立体声缓冲长度不是偶数。",
            Self::EmptyBlock => "待处理的音频缓冲不能为空。",
            Self::BlockTooLarge => "单次处理的音频采样帧数不得超过 65536。",
            Self::NonFiniteSample => "输入参数或采样数据包含 NaN 或无穷大。",
            Self::InvalidOversampleFactor => "过采样倍率仅支持 1、2 或 4。",
        }
    }
}

impl fmt::Display for VariMuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeConstantSpec {
    pub attack_ms: f32,
    pub release_fast_ms: f32,
    pub release_slow_ms: f32,
    pub program_blend: f32,
    pub auto_charge_threshold_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeConstantPreset {
    Position1FastFixed,
    Position2MediumFast,
    Position3Balanced,
    Position4SlowGlue,
    Position5ProgramAutoFast,
    Position6ProgramAutoDeep,
}

impl TimeConstantPreset {
    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::Position1FastFixed),
            1 => Some(Self::Position2MediumFast),
            2 => Some(Self::Position3Balanced),
            3 => Some(Self::Position4SlowGlue),
            4 => Some(Self::Position5ProgramAutoFast),
            5 => Some(Self::Position6ProgramAutoDeep),
            _ => None,
        }
    }

    pub fn index(&self) -> usize {
        match self {
            Self::Position1FastFixed => 0,
            Self::Position2MediumFast => 1,
            Self::Position3Balanced => 2,
            Self::Position4SlowGlue => 3,
            Self::Position5ProgramAutoFast => 4,
            Self::Position6ProgramAutoDeep => 5,
        }
    }

    pub fn all() -> [Self; 6] {
        [
            Self::Position1FastFixed,
            Self::Position2MediumFast,
            Self::Position3Balanced,
            Self::Position4SlowGlue,
            Self::Position5ProgramAutoFast,
            Self::Position6ProgramAutoDeep,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Position1FastFixed => "1 档：极快固定释放",
            Self::Position2MediumFast => "2 档：中快固定释放",
            Self::Position3Balanced => "3 档：均衡双时间常数",
            Self::Position4SlowGlue => "4 档：慢速粘合释放",
            Self::Position5ProgramAutoFast => "5 档：程序自适应快恢复",
            Self::Position6ProgramAutoDeep => "6 档：程序自适应深恢复",
        }
    }

    pub fn spec(&self) -> TimeConstantSpec {
        match self {
            Self::Position1FastFixed => TimeConstantSpec {
                attack_ms: 0.2_f32,
                release_fast_ms: 300.0_f32,
                release_slow_ms: 300.0_f32,
                program_blend: 0.0_f32,
                auto_charge_threshold_db: 12.0_f32,
            },
            Self::Position2MediumFast => TimeConstantSpec {
                attack_ms: 0.2_f32,
                release_fast_ms: 800.0_f32,
                release_slow_ms: 950.0_f32,
                program_blend: 0.12_f32,
                auto_charge_threshold_db: 10.0_f32,
            },
            Self::Position3Balanced => TimeConstantSpec {
                attack_ms: 0.4_f32,
                release_fast_ms: 1800.0_f32,
                release_slow_ms: 2600.0_f32,
                program_blend: 0.28_f32,
                auto_charge_threshold_db: 8.0_f32,
            },
            Self::Position4SlowGlue => TimeConstantSpec {
                attack_ms: 0.8_f32,
                release_fast_ms: 4200.0_f32,
                release_slow_ms: 6800.0_f32,
                program_blend: 0.42_f32,
                auto_charge_threshold_db: 6.5_f32,
            },
            Self::Position5ProgramAutoFast => TimeConstantSpec {
                attack_ms: 0.2_f32,
                release_fast_ms: 1000.0_f32,
                release_slow_ms: 10000.0_f32,
                program_blend: 0.72_f32,
                auto_charge_threshold_db: 5.0_f32,
            },
            Self::Position6ProgramAutoDeep => TimeConstantSpec {
                attack_ms: 0.4_f32,
                release_fast_ms: 300.0_f32,
                release_slow_ms: 25000.0_f32,
                program_blend: 0.88_f32,
                auto_charge_threshold_db: 3.5_f32,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelTopology {
    StereoLinked,
    DualMono,
    MidSideIndependent,
    MidOnly,
    SideOnly,
}

impl ChannelTopology {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声联动",
            Self::DualMono => "双单声道独立",
            Self::MidSideIndependent => "M/S 独立处理",
            Self::MidOnly => "仅处理 Mid 中置",
            Self::SideOnly => "仅处理 Side 侧声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubeStageVoicing {
    CleanPentode,
    WarmTriode,
    RichPushPull,
    VintageFairchild,
}

impl TubeStageVoicing {
    fn parameters(&self) -> (f32, f32, f32, f32) {
        match self {
            Self::CleanPentode => (0.04_f32, 0.14_f32, 0.08_f32, 0.12_f32),
            Self::WarmTriode => (0.14_f32, 0.26_f32, 0.20_f32, 0.22_f32),
            Self::RichPushPull => (0.09_f32, 0.34_f32, 0.28_f32, 0.28_f32),
            Self::VintageFairchild => (0.16_f32, 0.38_f32, 0.35_f32, 0.34_f32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreMaterial {
    SiliconSteel,
    NickelPermalloy,
    AmorphousIron,
    CustomVintage,
}

impl CoreMaterial {
    fn profile(&self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::SiliconSteel => (1.15_f32, 0.26_f32, 0.05_f32, 1.0_f32, 0.85_f32),
            Self::NickelPermalloy => (1.75_f32, 0.12_f32, 0.02_f32, 0.55_f32, 0.96_f32),
            Self::AmorphousIron => (1.42_f32, 0.18_f32, 0.03_f32, 0.72_f32, 0.92_f32),
            Self::CustomVintage => (0.95_f32, 0.36_f32, 0.11_f32, 1.25_f32, 0.78_f32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationOversample {
    X1,
    X2,
    X4,
}

impl SaturationOversample {
    pub fn factor(&self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn from_factor(factor: usize) -> Result<Self, VariMuError> {
        match factor {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            _ => Err(VariMuError::InvalidOversampleFactor),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicBreakdown {
    pub fundamental: f32,
    pub h2_even: f32,
    pub h3_odd: f32,
    pub h4_even: f32,
    pub h5_odd: f32,
    pub thd_percent: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSnapshot {
    pub gr_left_db: f32,
    pub gr_right_db: f32,
    pub gr_mid_db: f32,
    pub gr_side_db: f32,
    pub input_rms_db: f32,
    pub output_rms_db: f32,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub core_flux_peak: f32,
    pub effective_ratio_avg: f32,
    pub program_release_blend: f32,
    pub dc_offset_estimate: f32,
    pub clipped_samples: u64,
}

impl Default for MeterSnapshot {
    fn default() -> Self {
        Self {
            gr_left_db: 0.0_f32,
            gr_right_db: 0.0_f32,
            gr_mid_db: 0.0_f32,
            gr_side_db: 0.0_f32,
            input_rms_db: DB_FLOOR,
            output_rms_db: DB_FLOOR,
            input_peak_db: DB_FLOOR,
            output_peak_db: DB_FLOOR,
            core_flux_peak: 0.0_f32,
            effective_ratio_avg: 1.0_f32,
            program_release_blend: 0.0_f32,
            dc_offset_estimate: 0.0_f32,
            clipped_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariMuConfig {
    pub input_gain_db: f32,
    pub output_gain_db: f32,
    pub threshold_db: f32,
    pub side_threshold_offset_db: f32,
    pub max_ratio: f32,
    pub knee_width_db: f32,
    pub bias_voltage_v: f32,
    pub time_constant: TimeConstantPreset,
    pub topology: ChannelTopology,
    pub sidechain_hpf_hz: f32,
    pub sidechain_balance: f32,
    pub stereo_width: f32,
    pub mono_maker_hz: f32,
    pub dry_wet: f32,
    pub headroom_db: f32,
    pub tube_voicing: TubeStageVoicing,
    pub tube_asymmetry: f32,
    pub plate_sag: f32,
    pub transformer_enabled: bool,
    pub transformer_drive_db: f32,
    pub core_material: CoreMaterial,
    pub core_saturation: f32,
    pub core_flux_cutoff_hz: f32,
    pub core_hysteresis: f32,
    pub transformer_trim_db: f32,
    pub oversample: SaturationOversample,
    pub auto_makeup: bool,
    pub bypassed: bool,
}

impl Default for VariMuConfig {
    fn default() -> Self {
        Self::mastering_glue()
    }
}

impl VariMuConfig {
    pub fn mastering_glue() -> Self {
        Self {
            input_gain_db: 2.0_f32,
            output_gain_db: 0.0_f32,
            threshold_db: -18.0_f32,
            side_threshold_offset_db: 1.5_f32,
            max_ratio: 6.0_f32,
            knee_width_db: 16.0_f32,
            bias_voltage_v: -4.2_f32,
            time_constant: TimeConstantPreset::Position3Balanced,
            topology: ChannelTopology::MidSideIndependent,
            sidechain_hpf_hz: 90.0_f32,
            sidechain_balance: 0.0_f32,
            stereo_width: 1.0_f32,
            mono_maker_hz: 0.0_f32,
            dry_wet: 1.0_f32,
            headroom_db: 12.0_f32,
            tube_voicing: TubeStageVoicing::WarmTriode,
            tube_asymmetry: 0.14_f32,
            plate_sag: 0.22_f32,
            transformer_enabled: true,
            transformer_drive_db: 3.0_f32,
            core_material: CoreMaterial::NickelPermalloy,
            core_saturation: 0.35_f32,
            core_flux_cutoff_hz: 58.0_f32,
            core_hysteresis: 0.28_f32,
            transformer_trim_db: -0.5_f32,
            oversample: SaturationOversample::X2,
            auto_makeup: true,
            bypassed: false,
        }
    }

    pub fn vocal_velvet() -> Self {
        Self {
            input_gain_db: 4.5_f32,
            output_gain_db: -1.0_f32,
            threshold_db: -22.0_f32,
            side_threshold_offset_db: 0.0_f32,
            max_ratio: 10.0_f32,
            knee_width_db: 20.0_f32,
            bias_voltage_v: -3.4_f32,
            time_constant: TimeConstantPreset::Position5ProgramAutoFast,
            topology: ChannelTopology::StereoLinked,
            sidechain_hpf_hz: 110.0_f32,
            sidechain_balance: 0.0_f32,
            stereo_width: 1.0_f32,
            mono_maker_hz: 0.0_f32,
            dry_wet: 1.0_f32,
            headroom_db: 10.0_f32,
            tube_voicing: TubeStageVoicing::VintageFairchild,
            tube_asymmetry: 0.22_f32,
            plate_sag: 0.30_f32,
            transformer_enabled: true,
            transformer_drive_db: 4.5_f32,
            core_material: CoreMaterial::SiliconSteel,
            core_saturation: 0.48_f32,
            core_flux_cutoff_hz: 72.0_f32,
            core_hysteresis: 0.36_f32,
            transformer_trim_db: -0.8_f32,
            oversample: SaturationOversample::X4,
            auto_makeup: true,
            bypassed: false,
        }
    }

    pub fn drum_bus_punch() -> Self {
        Self {
            input_gain_db: 3.5_f32,
            output_gain_db: 0.5_f32,
            threshold_db: -16.0_f32,
            side_threshold_offset_db: 0.0_f32,
            max_ratio: 8.0_f32,
            knee_width_db: 12.0_f32,
            bias_voltage_v: -5.2_f32,
            time_constant: TimeConstantPreset::Position1FastFixed,
            topology: ChannelTopology::StereoLinked,
            sidechain_hpf_hz: 140.0_f32,
            sidechain_balance: 0.0_f32,
            stereo_width: 1.05_f32,
            mono_maker_hz: 85.0_f32,
            dry_wet: 0.78_f32,
            headroom_db: 14.0_f32,
            tube_voicing: TubeStageVoicing::RichPushPull,
            tube_asymmetry: 0.10_f32,
            plate_sag: 0.42_f32,
            transformer_enabled: true,
            transformer_drive_db: 6.5_f32,
            core_material: CoreMaterial::AmorphousIron,
            core_saturation: 0.62_f32,
            core_flux_cutoff_hz: 88.0_f32,
            core_hysteresis: 0.44_f32,
            transformer_trim_db: -1.5_f32,
            oversample: SaturationOversample::X4,
            auto_makeup: false,
            bypassed: false,
        }
    }

    pub fn stereo_width_sculpt() -> Self {
        Self {
            input_gain_db: 1.5_f32,
            output_gain_db: 0.0_f32,
            threshold_db: -20.0_f32,
            side_threshold_offset_db: -4.0_f32,
            max_ratio: 5.5_f32,
            knee_width_db: 18.0_f32,
            bias_voltage_v: -4.5_f32,
            time_constant: TimeConstantPreset::Position4SlowGlue,
            topology: ChannelTopology::MidSideIndependent,
            sidechain_hpf_hz: 120.0_f32,
            sidechain_balance: 0.0_f32,
            stereo_width: 1.28_f32,
            mono_maker_hz: 110.0_f32,
            dry_wet: 1.0_f32,
            headroom_db: 12.0_f32,
            tube_voicing: TubeStageVoicing::CleanPentode,
            tube_asymmetry: 0.08_f32,
            plate_sag: 0.16_f32,
            transformer_enabled: true,
            transformer_drive_db: 2.0_f32,
            core_material: CoreMaterial::NickelPermalloy,
            core_saturation: 0.25_f32,
            core_flux_cutoff_hz: 48.0_f32,
            core_hysteresis: 0.20_f32,
            transformer_trim_db: 0.0_f32,
            oversample: SaturationOversample::X2,
            auto_makeup: true,
            bypassed: false,
        }
    }

    pub fn vintage_transformer_warm() -> Self {
        Self {
            input_gain_db: 0.0_f32,
            output_gain_db: 0.0_f32,
            threshold_db: -14.0_f32,
            side_threshold_offset_db: 0.0_f32,
            max_ratio: 4.5_f32,
            knee_width_db: 24.0_f32,
            bias_voltage_v: -3.0_f32,
            time_constant: TimeConstantPreset::Position6ProgramAutoDeep,
            topology: ChannelTopology::DualMono,
            sidechain_hpf_hz: 65.0_f32,
            sidechain_balance: 0.0_f32,
            stereo_width: 1.0_f32,
            mono_maker_hz: 0.0_f32,
            dry_wet: 1.0_f32,
            headroom_db: 8.0_f32,
            tube_voicing: TubeStageVoicing::VintageFairchild,
            tube_asymmetry: 0.28_f32,
            plate_sag: 0.35_f32,
            transformer_enabled: true,
            transformer_drive_db: 9.0_f32,
            core_material: CoreMaterial::CustomVintage,
            core_saturation: 0.78_f32,
            core_flux_cutoff_hz: 96.0_f32,
            core_hysteresis: 0.58_f32,
            transformer_trim_db: -2.2_f32,
            oversample: SaturationOversample::X4,
            auto_makeup: false,
            bypassed: false,
        }
    }

    pub fn validate(&self) -> Result<(), VariMuError> {
        if !self.input_gain_db.is_finite()
            || !self.output_gain_db.is_finite()
            || !self.threshold_db.is_finite()
            || !self.side_threshold_offset_db.is_finite()
            || !self.max_ratio.is_finite()
            || !self.knee_width_db.is_finite()
            || !self.bias_voltage_v.is_finite()
            || !self.sidechain_hpf_hz.is_finite()
            || !self.sidechain_balance.is_finite()
            || !self.stereo_width.is_finite()
            || !self.mono_maker_hz.is_finite()
            || !self.dry_wet.is_finite()
            || !self.headroom_db.is_finite()
            || !self.tube_asymmetry.is_finite()
            || !self.plate_sag.is_finite()
            || !self.transformer_drive_db.is_finite()
            || !self.core_saturation.is_finite()
            || !self.core_flux_cutoff_hz.is_finite()
            || !self.core_hysteresis.is_finite()
            || !self.transformer_trim_db.is_finite()
        {
            return Err(VariMuError::NonFiniteSample);
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.input_gain_db) {
            return Err(VariMuError::InvalidInputGain);
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.output_gain_db) {
            return Err(VariMuError::InvalidOutputGain);
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.threshold_db) {
            return Err(VariMuError::InvalidThreshold);
        }
        if !(MIN_RATIO..=MAX_RATIO).contains(&self.max_ratio) {
            return Err(VariMuError::InvalidRatio);
        }
        if !(MIN_KNEE_DB..=MAX_KNEE_DB).contains(&self.knee_width_db) {
            return Err(VariMuError::InvalidKneeWidth);
        }
        if !(MIN_BIAS_VOLTS..=MAX_BIAS_VOLTS).contains(&self.bias_voltage_v) {
            return Err(VariMuError::InvalidBiasVoltage);
        }
        if !(MIN_SIDECHAIN_HPF_HZ..=MAX_SIDECHAIN_HPF_HZ).contains(&self.sidechain_hpf_hz) {
            return Err(VariMuError::InvalidSidechainHpf);
        }
        if !(-1.0_f32..=1.0_f32).contains(&self.sidechain_balance) {
            return Err(VariMuError::InvalidSidechainBalance);
        }
        if !(0.0_f32..=MAX_STEREO_WIDTH).contains(&self.stereo_width) {
            return Err(VariMuError::InvalidStereoWidth);
        }
        if !(0.0_f32..=1.0_f32).contains(&self.dry_wet) {
            return Err(VariMuError::InvalidDryWet);
        }
        if !(MIN_HEADROOM_DB..=MAX_HEADROOM_DB).contains(&self.headroom_db) {
            return Err(VariMuError::InvalidHeadroom);
        }
        if !(-12.0_f32..=24.0_f32).contains(&self.transformer_drive_db) {
            return Err(VariMuError::InvalidTransformerDrive);
        }
        if !(0.0_f32..=1.0_f32).contains(&self.core_saturation) {
            return Err(VariMuError::InvalidCoreSaturation);
        }
        if !(MIN_CORE_CUTOFF_HZ..=MAX_CORE_CUTOFF_HZ).contains(&self.core_flux_cutoff_hz) {
            return Err(VariMuError::InvalidCoreFluxCutoff);
        }
        if !(0.0_f32..=1.0_f32).contains(&self.core_hysteresis) {
            return Err(VariMuError::InvalidCoreHysteresis);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    value: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            value: initial,
            coeff: one_pole_coeff_ms(time_ms, sample_rate_hz),
        }
    }

    fn set_time_ms(&mut self, time_ms: f32, sample_rate_hz: f32) {
        self.coeff = one_pole_coeff_ms(time_ms, sample_rate_hz);
    }

    fn snap(&mut self, target: f32) {
        self.value = target;
    }

    #[inline]
    fn next(&mut self, target: f32) -> f32 {
        self.value = flush_denormal(self.value + self.coeff * (target - self.value));
        self.value
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let coeff = clamp_f32(
            1.0_f32 - one_pole_coeff_hz(cutoff_hz, sample_rate_hz),
            0.9_f32,
            0.9999_f32,
        );
        Self {
            coeff,
            prev_in: 0.0_f32,
            prev_out: 0.0_f32,
        }
    }

    fn configure(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        self.coeff = clamp_f32(
            1.0_f32 - one_pole_coeff_hz(cutoff_hz, sample_rate_hz),
            0.9_f32,
            0.9999_f32,
        );
    }

    fn reset(&mut self) {
        self.prev_in = 0.0_f32;
        self.prev_out = 0.0_f32;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = flush_denormal(input - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadFilter {
    fn identity() -> Self {
        Self {
            b0: 1.0_f32,
            b1: 0.0_f32,
            b2: 0.0_f32,
            a1: 0.0_f32,
            a2: 0.0_f32,
            z1: 0.0_f32,
            z2: 0.0_f32,
        }
    }

    fn set_lowpass(&mut self, freq_hz: f32, q: f32, sample_rate_hz: f32) {
        let sr = max_f32(sample_rate_hz, MIN_SAMPLE_RATE);
        let fc = clamp_f32(freq_hz, 5.0_f32, 0.45_f32 * sr);
        let w0 = TAU * fc / sr;
        let cos_w0 = cos_f32(w0);
        let sin_w0 = sin_f32(w0);
        let alpha = sin_w0 / (2.0_f32 * max_f32(q, 0.1_f32));
        let a0 = 1.0_f32 + alpha;
        let inv_a0 = 1.0_f32 / a0;
        let one_minus_cos = 1.0_f32 - cos_w0;
        self.b0 = (0.5_f32 * one_minus_cos) * inv_a0;
        self.b1 = one_minus_cos * inv_a0;
        self.b2 = (0.5_f32 * one_minus_cos) * inv_a0;
        self.a1 = (-2.0_f32 * cos_w0) * inv_a0;
        self.a2 = (1.0_f32 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, freq_hz: f32, q: f32, sample_rate_hz: f32) {
        let sr = max_f32(sample_rate_hz, MIN_SAMPLE_RATE);
        let fc = clamp_f32(freq_hz, 5.0_f32, 0.45_f32 * sr);
        let w0 = TAU * fc / sr;
        let cos_w0 = cos_f32(w0);
        let sin_w0 = sin_f32(w0);
        let alpha = sin_w0 / (2.0_f32 * max_f32(q, 0.1_f32));
        let a0 = 1.0_f32 + alpha;
        let inv_a0 = 1.0_f32 / a0;
        let one_plus_cos = 1.0_f32 + cos_w0;
        self.b0 = (0.5_f32 * one_plus_cos) * inv_a0;
        self.b1 = -one_plus_cos * inv_a0;
        self.b2 = (0.5_f32 * one_plus_cos) * inv_a0;
        self.a1 = (-2.0_f32 * cos_w0) * inv_a0;
        self.a2 = (1.0_f32 - alpha) * inv_a0;
    }

    fn set_low_shelf(&mut self, freq_hz: f32, gain_db: f32, slope: f32, sample_rate_hz: f32) {
        let sr = max_f32(sample_rate_hz, MIN_SAMPLE_RATE);
        let fc = clamp_f32(freq_hz, 15.0_f32, 0.42_f32 * sr);
        let a = pow10_f32(clamp_f32(gain_db, -18.0_f32, 18.0_f32) * 0.025_f32);
        let w0 = TAU * fc / sr;
        let cos_w0 = cos_f32(w0);
        let sin_w0 = sin_f32(w0);
        let s = clamp_f32(slope, 0.2_f32, 1.5_f32);
        let alpha = (sin_w0 * 0.5_f32)
            * sqrt_f32(max_f32(
                (a + 1.0_f32 / a) * (1.0_f32 / s - 1.0_f32) + 2.0_f32,
                0.01_f32,
            ));
        let two_sqrt_a_alpha = 2.0_f32 * sqrt_f32(a) * alpha;
        let a_plus_1 = a + 1.0_f32;
        let a_minus_1 = a - 1.0_f32;
        let a0 = a_plus_1 + a_minus_1 * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0_f32 / max_f32(a0, TINY_EPS);
        self.b0 = (a * (a_plus_1 - a_minus_1 * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (2.0_f32 * a * (a_minus_1 - a_plus_1 * cos_w0)) * inv_a0;
        self.b2 = (a * (a_plus_1 - a_minus_1 * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (-2.0_f32 * (a_minus_1 + a_plus_1 * cos_w0)) * inv_a0;
        self.a2 = (a_plus_1 + a_minus_1 * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0_f32;
        self.z2 = 0.0_f32;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct VariMuGainCurve {
    threshold_db: f32,
    max_ratio: f32,
    knee_width_db: f32,
    bias_voltage_v: f32,
}

impl VariMuGainCurve {
    fn new(threshold_db: f32, max_ratio: f32, knee_width_db: f32, bias_voltage_v: f32) -> Self {
        Self {
            threshold_db,
            max_ratio: clamp_f32(max_ratio, MIN_RATIO, MAX_RATIO),
            knee_width_db: clamp_f32(knee_width_db, MIN_KNEE_DB, MAX_KNEE_DB),
            bias_voltage_v: clamp_f32(bias_voltage_v, MIN_BIAS_VOLTS, MAX_BIAS_VOLTS),
        }
    }

    fn bias_softness(&self) -> f32 {
        clamp_f32(
            (abs_f32(self.bias_voltage_v) - 0.5_f32) / 11.5_f32,
            0.0_f32,
            1.0_f32,
        )
    }

    #[inline]
    fn transconductance_factor(&self, control_over_db: f32) -> f32 {
        let softness = self.bias_softness();
        let grid_scale = 0.065_f32 + 0.055_f32 * (1.0_f32 - softness);
        let v_eff = max_f32(control_over_db, 0.0_f32) * grid_scale;
        1.0_f32 / (1.0_f32 + v_eff * (1.0_f32 + 0.35_f32 * v_eff))
    }

    #[inline]
    fn progressive_ratio(&self, input_db: f32) -> f32 {
        let half_knee = 0.5_f32 * self.knee_width_db;
        let over = input_db - (self.threshold_db - half_knee);
        if over <= 0.0_f32 {
            return 1.0_f32;
        }
        let softness = self.bias_softness();
        let curve_span = self.knee_width_db * (0.9_f32 + 0.9_f32 * softness) + 12.0_f32;
        let norm = clamp_f32(over / curve_span, 0.0_f32, 4.0_f32);
        let s_curve = tanh_f32(norm * (1.0_f32 + 0.25_f32 * norm));
        1.0_f32 + (self.max_ratio - 1.0_f32) * s_curve
    }

    #[inline]
    fn gain_reduction_db(&self, input_db: f32) -> (f32, f32) {
        let half_knee = 0.5_f32 * self.knee_width_db;
        let delta = input_db - self.threshold_db;
        let ratio = self.progressive_ratio(input_db);
        let slope = 1.0_f32 - (1.0_f32 / max_f32(ratio, 1.0_f32));

        let raw_over = if delta <= -half_knee {
            0.0_f32
        } else if delta < half_knee {
            let x = delta + half_knee;
            (x * x) / (2.0_f32 * max_f32(self.knee_width_db, TINY_EPS))
        } else {
            delta
        };

        let gm = self.transconductance_factor(raw_over);
        let mu_boost = 1.0_f32 + 0.18_f32 * (1.0_f32 - gm);
        let gr_db = clamp_f32(raw_over * slope * mu_boost, 0.0_f32, 48.0_f32);
        (gr_db, ratio)
    }
}

#[derive(Debug, Clone, Copy)]
struct DualStageEnvelope {
    fast_env_db: f32,
    slow_env_db: f32,
    charge_state: f32,
    attack_coeff: f32,
    release_fast_coeff: f32,
    release_slow_coeff: f32,
    program_blend: f32,
    auto_charge_threshold_db: f32,
    effective_blend: f32,
}

impl DualStageEnvelope {
    fn new(preset: TimeConstantPreset, sample_rate_hz: f32) -> Self {
        let spec = preset.spec();
        Self {
            fast_env_db: 0.0_f32,
            slow_env_db: 0.0_f32,
            charge_state: 0.0_f32,
            attack_coeff: one_pole_coeff_ms(spec.attack_ms, sample_rate_hz),
            release_fast_coeff: one_pole_coeff_ms(spec.release_fast_ms, sample_rate_hz),
            release_slow_coeff: one_pole_coeff_ms(spec.release_slow_ms, sample_rate_hz),
            program_blend: spec.program_blend,
            auto_charge_threshold_db: spec.auto_charge_threshold_db,
            effective_blend: 0.0_f32,
        }
    }

    fn configure(&mut self, preset: TimeConstantPreset, sample_rate_hz: f32) {
        let spec = preset.spec();
        self.attack_coeff = one_pole_coeff_ms(spec.attack_ms, sample_rate_hz);
        self.release_fast_coeff = one_pole_coeff_ms(spec.release_fast_ms, sample_rate_hz);
        self.release_slow_coeff = one_pole_coeff_ms(spec.release_slow_ms, sample_rate_hz);
        self.program_blend = spec.program_blend;
        self.auto_charge_threshold_db = spec.auto_charge_threshold_db;
    }

    fn reset(&mut self) {
        self.fast_env_db = 0.0_f32;
        self.slow_env_db = 0.0_f32;
        self.charge_state = 0.0_f32;
        self.effective_blend = 0.0_f32;
    }

    #[inline]
    fn process(&mut self, target_gr_db: f32) -> f32 {
        let target = clamp_f32(target_gr_db, 0.0_f32, 48.0_f32);
        let c_fast = if target > self.fast_env_db {
            self.attack_coeff
        } else {
            self.release_fast_coeff
        };
        let c_slow = if target > self.slow_env_db {
            self.attack_coeff * 0.45_f32
        } else {
            self.release_slow_coeff
        };
        self.fast_env_db = flush_denormal(self.fast_env_db + c_fast * (target - self.fast_env_db));
        self.slow_env_db = flush_denormal(self.slow_env_db + c_slow * (target - self.slow_env_db));

        let excess = clamp_f32(
            target / max_f32(self.auto_charge_threshold_db, 1.0_f32),
            0.0_f32,
            1.5_f32,
        );
        let charge_rate = if excess > self.charge_state {
            self.attack_coeff * 0.18_f32
        } else {
            self.release_slow_coeff * 0.65_f32
        };
        self.charge_state = flush_denormal(clamp_f32(
            self.charge_state + charge_rate * (min_f32(excess, 1.0_f32) - self.charge_state),
            0.0_f32,
            1.0_f32,
        ));
        self.effective_blend = self.program_blend * self.charge_state;
        self.fast_env_db * (1.0_f32 - self.effective_blend)
            + max_f32(self.fast_env_db, self.slow_env_db) * self.effective_blend
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainDetector {
    hpf: BiquadFilter,
    rms_sq: f32,
    rms_coeff: f32,
    peak_env: f32,
    peak_release: f32,
}

impl SidechainDetector {
    fn new(hpf_hz: f32, sample_rate_hz: f32) -> Self {
        let mut hpf = BiquadFilter::identity();
        hpf.set_highpass(hpf_hz, HALF_SQRT2, sample_rate_hz);
        Self {
            hpf,
            rms_sq: 0.0_f32,
            rms_coeff: one_pole_coeff_ms(8.0_f32, sample_rate_hz),
            peak_env: 0.0_f32,
            peak_release: one_pole_coeff_ms(12.0_f32, sample_rate_hz),
        }
    }

    fn configure(&mut self, hpf_hz: f32, sample_rate_hz: f32) {
        self.hpf.set_highpass(hpf_hz, HALF_SQRT2, sample_rate_hz);
        self.rms_coeff = one_pole_coeff_ms(8.0_f32, sample_rate_hz);
        self.peak_release = one_pole_coeff_ms(12.0_f32, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.rms_sq = 0.0_f32;
        self.peak_env = 0.0_f32;
    }

    #[inline]
    fn detect_db(&mut self, sample: f32) -> f32 {
        let filtered = self.hpf.process(sample);
        let mag = abs_f32(filtered);
        self.rms_sq =
            flush_denormal(self.rms_sq + self.rms_coeff * (filtered * filtered - self.rms_sq));
        if mag > self.peak_env {
            self.peak_env = mag;
        } else {
            self.peak_env =
                flush_denormal(self.peak_env + self.peak_release * (mag - self.peak_env));
        }
        let rms = sqrt_f32(max_f32(self.rms_sq, 0.0_f32));
        let hybrid = 0.62_f32 * rms + 0.38_f32 * self.peak_env;
        lin_to_db(hybrid)
    }
}

#[derive(Debug, Clone, Copy)]
struct PushPullTubeStage {
    voicing: TubeStageVoicing,
    asymmetry: f32,
    plate_sag: f32,
    sag_env: f32,
    sag_coeff: f32,
    dc_blocker: DcBlocker,
}

impl PushPullTubeStage {
    fn new(voicing: TubeStageVoicing, asymmetry: f32, plate_sag: f32, sample_rate_hz: f32) -> Self {
        Self {
            voicing,
            asymmetry: clamp_f32(asymmetry, 0.0_f32, 1.0_f32),
            plate_sag: clamp_f32(plate_sag, 0.0_f32, 1.0_f32),
            sag_env: 0.0_f32,
            sag_coeff: one_pole_coeff_ms(35.0_f32, sample_rate_hz),
            dc_blocker: DcBlocker::new(DC_BLOCK_CUTOFF_HZ, sample_rate_hz),
        }
    }

    fn configure(
        &mut self,
        voicing: TubeStageVoicing,
        asymmetry: f32,
        plate_sag: f32,
        sample_rate_hz: f32,
    ) {
        self.voicing = voicing;
        self.asymmetry = clamp_f32(asymmetry, 0.0_f32, 1.0_f32);
        self.plate_sag = clamp_f32(plate_sag, 0.0_f32, 1.0_f32);
        self.sag_coeff = one_pole_coeff_ms(35.0_f32, sample_rate_hz);
        self.dc_blocker
            .configure(DC_BLOCK_CUTOFF_HZ, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.sag_env = 0.0_f32;
        self.dc_blocker.reset();
    }

    #[inline]
    fn process(&mut self, input: f32, gr_db: f32) -> f32 {
        let (even_base, odd_base, sag_scale, drive_scale) = self.voicing.parameters();
        let current_draw = clamp_f32(abs_f32(input) + 0.06_f32 * gr_db, 0.0_f32, 3.0_f32);
        self.sag_env =
            flush_denormal(self.sag_env + self.sag_coeff * (current_draw - self.sag_env));
        let supply_headroom = clamp_f32(
            1.0_f32 - self.plate_sag * sag_scale * self.sag_env,
            0.58_f32,
            1.0_f32,
        );

        let drive = 1.0_f32 + drive_scale * (0.45_f32 + 0.04_f32 * gr_db);
        let x = input * drive / supply_headroom;
        let bias_shift = self.asymmetry * (even_base + 0.14_f32);

        let pos = tanh_f32(x + bias_shift);
        let neg = tanh_f32(x - bias_shift * (0.65_f32 - 0.25_f32 * odd_base));
        let push_pull = 0.5_f32 * (pos + neg);
        let odd_cubic = x - (odd_base * 0.18_f32) * (x * x * x) / (1.0_f32 + 0.5_f32 * x * x);
        let shaped = (0.72_f32 * push_pull + 0.28_f32 * tanh_f32(odd_cubic)) * supply_headroom;
        let norm_drive = max_f32(tanh_f32(drive), 0.25_f32);
        self.dc_blocker.process(shaped / norm_drive)
    }
}

#[derive(Debug, Clone, Copy)]
struct IronCoreTransformer {
    material: CoreMaterial,
    drive_lin: f32,
    trim_lin: f32,
    saturation: f32,
    flux_cutoff_hz: f32,
    hysteresis: f32,
    sample_rate_hz: f32,
    flux_state: f32,
    prev_flux: f32,
    hyst_branch: f32,
    flux_leak_coeff: f32,
    eddy_lpf: BiquadFilter,
    bump_shelf: BiquadFilter,
    dc_blocker: DcBlocker,
    peak_flux_util: f32,
}

impl IronCoreTransformer {
    fn new(
        material: CoreMaterial,
        drive_db: f32,
        trim_db: f32,
        saturation: f32,
        flux_cutoff_hz: f32,
        hysteresis: f32,
        sample_rate_hz: f32,
    ) -> Self {
        let mut t = Self {
            material,
            drive_lin: db_to_lin(drive_db),
            trim_lin: db_to_lin(trim_db),
            saturation: clamp_f32(saturation, 0.0_f32, 1.0_f32),
            flux_cutoff_hz: clamp_f32(flux_cutoff_hz, MIN_CORE_CUTOFF_HZ, MAX_CORE_CUTOFF_HZ),
            hysteresis: clamp_f32(hysteresis, 0.0_f32, 1.0_f32),
            sample_rate_hz: max_f32(sample_rate_hz, MIN_SAMPLE_RATE),
            flux_state: 0.0_f32,
            prev_flux: 0.0_f32,
            hyst_branch: 0.0_f32,
            flux_leak_coeff: 0.995_f32,
            eddy_lpf: BiquadFilter::identity(),
            bump_shelf: BiquadFilter::identity(),
            dc_blocker: DcBlocker::new(6.0_f32, sample_rate_hz),
            peak_flux_util: 0.0_f32,
        };
        t.update_coeffs();
        t
    }

    fn configure(
        &mut self,
        material: CoreMaterial,
        drive_db: f32,
        trim_db: f32,
        saturation: f32,
        flux_cutoff_hz: f32,
        hysteresis: f32,
        sample_rate_hz: f32,
    ) {
        self.material = material;
        self.drive_lin = db_to_lin(drive_db);
        self.trim_lin = db_to_lin(trim_db);
        self.saturation = clamp_f32(saturation, 0.0_f32, 1.0_f32);
        self.flux_cutoff_hz = clamp_f32(flux_cutoff_hz, MIN_CORE_CUTOFF_HZ, MAX_CORE_CUTOFF_HZ);
        self.hysteresis = clamp_f32(hysteresis, 0.0_f32, 1.0_f32);
        self.sample_rate_hz = max_f32(sample_rate_hz, MIN_SAMPLE_RATE);
        self.update_coeffs();
    }

    fn update_coeffs(&mut self) {
        let (_, _, _, bump_scale, hf_factor) = self.material.profile();
        let leak = one_pole_coeff_hz(self.flux_cutoff_hz, self.sample_rate_hz);
        self.flux_leak_coeff = clamp_f32(1.0_f32 - leak, 0.72_f32, 0.9992_f32);
        let eddy_freq = clamp_f32(
            self.sample_rate_hz * 0.42_f32 * hf_factor,
            12000.0_f32,
            0.45_f32 * self.sample_rate_hz,
        );
        self.eddy_lpf
            .set_lowpass(eddy_freq, 0.68_f32, self.sample_rate_hz);
        let shelf_gain = 1.4_f32 * self.saturation * bump_scale;
        self.bump_shelf.set_low_shelf(
            self.flux_cutoff_hz * 1.15_f32,
            shelf_gain,
            0.75_f32,
            self.sample_rate_hz,
        );
        self.dc_blocker.configure(6.0_f32, self.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.flux_state = 0.0_f32;
        self.prev_flux = 0.0_f32;
        self.hyst_branch = 0.0_f32;
        self.peak_flux_util = 0.0_f32;
        self.eddy_lpf.reset();
        self.bump_shelf.reset();
        self.dc_blocker.reset();
    }

    #[inline]
    fn bh_saturate(&self, flux: f32, hyst: f32) -> f32 {
        let (sat_knee, harm_mix, asym, _, _) = self.material.profile();
        let eff_knee = max_f32(sat_knee * (1.25_f32 - 0.85_f32 * self.saturation), 0.22_f32);
        let shifted = flux
            + hyst * self.hysteresis * 0.22_f32
            + asym * self.saturation * flux * flux * 0.35_f32;
        let scaled = shifted / eff_knee;
        let primary = tanh_f32(scaled);
        let cubic_blend = primary
            + harm_mix * self.saturation * 0.14_f32 * (primary - primary * primary * primary);
        cubic_blend * eff_knee
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let driven = input * self.drive_lin;
        let lf_scale = (self.flux_cutoff_hz / max_f32(self.sample_rate_hz, MIN_SAMPLE_RATE)) * TAU;
        let integrated = self.flux_state * self.flux_leak_coeff
            + driven * max_f32(lf_scale * 2.2_f32, 0.004_f32);
        let flux_delta = integrated - self.prev_flux;
        self.hyst_branch = flush_denormal(clamp_f32(
            0.86_f32 * self.hyst_branch
                + 0.14_f32
                    * copysign_f32(min_f32(abs_f32(flux_delta) * 18.0_f32, 1.0_f32), flux_delta),
            -1.0_f32,
            1.0_f32,
        ));

        let util = clamp_f32(
            abs_f32(integrated) * (0.7_f32 + 1.6_f32 * self.saturation),
            0.0_f32,
            2.0_f32,
        );
        if util > self.peak_flux_util {
            self.peak_flux_util = util;
        }

        let b_sat = self.bh_saturate(integrated, self.hyst_branch);
        let b_prev_sat = self.bh_saturate(self.prev_flux, self.hyst_branch);
        let induced_ratio = if abs_f32(flux_delta) > 1.0e-5_f32 {
            clamp_f32((b_sat - b_prev_sat) / flux_delta, 0.15_f32, 1.35_f32)
        } else {
            1.0_f32
        };

        self.prev_flux = flush_denormal(integrated);
        self.flux_state = flush_denormal(clamp_f32(integrated, -6.0_f32, 6.0_f32));

        let lf_saturated =
            driven * (1.0_f32 - self.saturation * 0.85_f32 * (1.0_f32 - induced_ratio));
        let core_harmonic = (b_sat - integrated) * (0.65_f32 * self.saturation);
        let wind_sum = lf_saturated + core_harmonic;
        let bumped = self.bump_shelf.process(wind_sum);
        let damped = self.eddy_lpf.process(bumped);
        let cleaned = self.dc_blocker.process(damped);
        let comp = 1.0_f32 / max_f32(self.drive_lin, 0.25_f32);
        cleaned * comp * self.trim_lin
    }
}

#[derive(Debug, Clone, Copy)]
struct Oversampler {
    factor: usize,
    up_lpf_a: BiquadFilter,
    up_lpf_b: BiquadFilter,
    dn_lpf_a: BiquadFilter,
    dn_lpf_b: BiquadFilter,
    prev_in: f32,
}

impl Oversampler {
    fn new(mode: SaturationOversample, base_rate_hz: f32) -> Self {
        let mut o = Self {
            factor: mode.factor(),
            up_lpf_a: BiquadFilter::identity(),
            up_lpf_b: BiquadFilter::identity(),
            dn_lpf_a: BiquadFilter::identity(),
            dn_lpf_b: BiquadFilter::identity(),
            prev_in: 0.0_f32,
        };
        o.configure(mode, base_rate_hz);
        o
    }

    fn configure(&mut self, mode: SaturationOversample, base_rate_hz: f32) {
        self.factor = mode.factor();
        let os_rate = max_f32(base_rate_hz, MIN_SAMPLE_RATE) * (self.factor as f32);
        let cutoff = clamp_f32(0.42_f32 * base_rate_hz, 3200.0_f32, 0.45_f32 * os_rate);
        self.up_lpf_a.set_lowpass(cutoff, 0.5411961_f32, os_rate);
        self.up_lpf_b.set_lowpass(cutoff, 1.3065630_f32, os_rate);
        self.dn_lpf_a.set_lowpass(cutoff, 0.5411961_f32, os_rate);
        self.dn_lpf_b.set_lowpass(cutoff, 1.3065630_f32, os_rate);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0_f32;
        self.up_lpf_a.reset();
        self.up_lpf_b.reset();
        self.dn_lpf_a.reset();
        self.dn_lpf_b.reset();
    }

    #[inline]
    fn process_with<F: FnMut(f32) -> f32>(&mut self, input: f32, mut f: F) -> f32 {
        if self.factor <= 1 {
            return f(input);
        }
        let inv_n = 1.0_f32 / (self.factor as f32);
        let mut last = 0.0_f32;
        for step in 0..self.factor {
            let t = ((step + 1) as f32) * inv_n;
            let interp = self.prev_in + (input - self.prev_in) * t;
            let up = self.up_lpf_b.process(self.up_lpf_a.process(interp));
            let shaped = f(up);
            last = self.dn_lpf_b.process(self.dn_lpf_a.process(shaped));
        }
        self.prev_in = input;
        last
    }
}

#[derive(Debug, Clone, Copy)]
struct MidSideMatrix {
    mono_lpf: BiquadFilter,
    mono_hpf: BiquadFilter,
    mono_enabled: bool,
}

impl MidSideMatrix {
    fn new(mono_maker_hz: f32, sample_rate_hz: f32) -> Self {
        let mut m = Self {
            mono_lpf: BiquadFilter::identity(),
            mono_hpf: BiquadFilter::identity(),
            mono_enabled: false,
        };
        m.configure(mono_maker_hz, sample_rate_hz);
        m
    }

    fn configure(&mut self, mono_maker_hz: f32, sample_rate_hz: f32) {
        if mono_maker_hz >= 20.0_f32 {
            let fc = clamp_f32(mono_maker_hz, 20.0_f32, 400.0_f32);
            self.mono_lpf.set_lowpass(fc, HALF_SQRT2, sample_rate_hz);
            self.mono_hpf.set_highpass(fc, HALF_SQRT2, sample_rate_hz);
            self.mono_enabled = true;
        } else {
            self.mono_enabled = false;
        }
    }

    fn reset(&mut self) {
        self.mono_lpf.reset();
        self.mono_hpf.reset();
    }

    #[inline]
    fn encode(left: f32, right: f32) -> (f32, f32) {
        ((left + right) * HALF_SQRT2, (left - right) * HALF_SQRT2)
    }

    #[inline]
    fn decode(mid: f32, side: f32) -> (f32, f32) {
        ((mid + side) * HALF_SQRT2, (mid - side) * HALF_SQRT2)
    }

    #[inline]
    fn apply_width_and_mono(&mut self, mid: f32, side: f32, width: f32) -> (f32, f32) {
        let scaled_side = side * clamp_f32(width, 0.0_f32, MAX_STEREO_WIDTH);
        if self.mono_enabled {
            let side_hi = self.mono_hpf.process(scaled_side);
            let _ = self.mono_lpf.process(scaled_side);
            (mid, side_hi)
        } else {
            (mid, scaled_side)
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelProcessorState {
    detector: SidechainDetector,
    envelope: DualStageEnvelope,
    tube: PushPullTubeStage,
    transformer: IronCoreTransformer,
    oversampler: Oversampler,
    last_gr_db: f32,
    last_ratio: f32,
}

impl ChannelProcessorState {
    fn new(config: &VariMuConfig, sample_rate_hz: f32) -> Self {
        let os_rate = sample_rate_hz * (config.oversample.factor() as f32);
        Self {
            detector: SidechainDetector::new(config.sidechain_hpf_hz, sample_rate_hz),
            envelope: DualStageEnvelope::new(config.time_constant, sample_rate_hz),
            tube: PushPullTubeStage::new(
                config.tube_voicing,
                config.tube_asymmetry,
                config.plate_sag,
                os_rate,
            ),
            transformer: IronCoreTransformer::new(
                config.core_material,
                config.transformer_drive_db,
                config.transformer_trim_db,
                config.core_saturation,
                config.core_flux_cutoff_hz,
                config.core_hysteresis,
                os_rate,
            ),
            oversampler: Oversampler::new(config.oversample, sample_rate_hz),
            last_gr_db: 0.0_f32,
            last_ratio: 1.0_f32,
        }
    }

    fn configure(&mut self, config: &VariMuConfig, sample_rate_hz: f32) {
        let os_rate = sample_rate_hz * (config.oversample.factor() as f32);
        self.detector
            .configure(config.sidechain_hpf_hz, sample_rate_hz);
        self.envelope
            .configure(config.time_constant, sample_rate_hz);
        self.tube.configure(
            config.tube_voicing,
            config.tube_asymmetry,
            config.plate_sag,
            os_rate,
        );
        self.transformer.configure(
            config.core_material,
            config.transformer_drive_db,
            config.transformer_trim_db,
            config.core_saturation,
            config.core_flux_cutoff_hz,
            config.core_hysteresis,
            os_rate,
        );
        self.oversampler
            .configure(config.oversample, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.detector.reset();
        self.envelope.reset();
        self.tube.reset();
        self.transformer.reset();
        self.oversampler.reset();
        self.last_gr_db = 0.0_f32;
        self.last_ratio = 1.0_f32;
    }

    #[inline]
    fn process_saturation(&mut self, sample: f32, gr_db: f32, transformer_enabled: bool) -> f32 {
        let tube = &mut self.tube;
        let transformer = &mut self.transformer;
        self.oversampler.process_with(sample, |s| {
            let tubed = tube.process(s, gr_db);
            if transformer_enabled {
                transformer.process(tubed)
            } else {
                tubed
            }
        })
    }
}

#[derive(Debug, Clone)]
pub struct VariMuTubeTransformerSaturator {
    sample_rate_hz: f32,
    config: VariMuConfig,
    ch_a: ChannelProcessorState,
    ch_b: ChannelProcessorState,
    ms_matrix: MidSideMatrix,
    input_gain_sm: OnePoleSmoother,
    output_gain_sm: OnePoleSmoother,
    dry_wet_sm: OnePoleSmoother,
    width_sm: OnePoleSmoother,
    in_rms_sq: f32,
    out_rms_sq: f32,
    meter_coeff: f32,
    in_peak: f32,
    out_peak: f32,
    dc_est: f32,
    dc_est_coeff: f32,
    clipped_samples: u64,
}

impl VariMuTubeTransformerSaturator {
    pub fn new(sample_rate_hz: f32, config: VariMuConfig) -> Result<Self, VariMuError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate_hz)
        {
            return Err(VariMuError::InvalidSampleRate);
        }
        config.validate()?;
        let makeup = Self::compute_auto_makeup_db(&config);
        Ok(Self {
            sample_rate_hz,
            config,
            ch_a: ChannelProcessorState::new(&config, sample_rate_hz),
            ch_b: ChannelProcessorState::new(&config, sample_rate_hz),
            ms_matrix: MidSideMatrix::new(config.mono_maker_hz, sample_rate_hz),
            input_gain_sm: OnePoleSmoother::new(
                db_to_lin(config.input_gain_db),
                12.0_f32,
                sample_rate_hz,
            ),
            output_gain_sm: OnePoleSmoother::new(
                db_to_lin(config.output_gain_db + makeup),
                12.0_f32,
                sample_rate_hz,
            ),
            dry_wet_sm: OnePoleSmoother::new(config.dry_wet, 10.0_f32, sample_rate_hz),
            width_sm: OnePoleSmoother::new(config.stereo_width, 15.0_f32, sample_rate_hz),
            in_rms_sq: 0.0_f32,
            out_rms_sq: 0.0_f32,
            meter_coeff: one_pole_coeff_ms(80.0_f32, sample_rate_hz),
            in_peak: 0.0_f32,
            out_peak: 0.0_f32,
            dc_est: 0.0_f32,
            dc_est_coeff: one_pole_coeff_ms(120.0_f32, sample_rate_hz),
            clipped_samples: 0,
        })
    }

    pub fn with_default_config(sample_rate_hz: f32) -> Result<Self, VariMuError> {
        Self::new(sample_rate_hz, VariMuConfig::default())
    }

    fn compute_auto_makeup_db(config: &VariMuConfig) -> f32 {
        if !config.auto_makeup {
            return 0.0_f32;
        }
        let curve = VariMuGainCurve::new(
            config.threshold_db,
            config.max_ratio,
            config.knee_width_db,
            config.bias_voltage_v,
        );
        let ref_db = clamp_f32(
            -config.headroom_db + config.input_gain_db,
            MIN_THRESHOLD_DB,
            0.0_f32,
        );
        let (gr_ref, _) = curve.gain_reduction_db(ref_db);
        clamp_f32(gr_ref * 0.65_f32, 0.0_f32, 12.0_f32)
    }

    pub fn config(&self) -> &VariMuConfig {
        &self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn is_bypassed(&self) -> bool {
        self.config.bypassed
    }

    pub fn latency_samples(&self) -> usize {
        match self.config.oversample {
            SaturationOversample::X1 => 0,
            SaturationOversample::X2 => 1,
            SaturationOversample::X4 => 2,
        }
    }

    pub fn set_config(&mut self, config: VariMuConfig) -> Result<(), VariMuError> {
        config.validate()?;
        let old_os = self.config.oversample;
        self.config = config;
        self.ch_a.configure(&self.config, self.sample_rate_hz);
        self.ch_b.configure(&self.config, self.sample_rate_hz);
        self.ms_matrix
            .configure(self.config.mono_maker_hz, self.sample_rate_hz);
        if old_os != self.config.oversample {
            self.ch_a.oversampler.reset();
            self.ch_b.oversampler.reset();
        }
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), VariMuError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate_hz)
        {
            return Err(VariMuError::InvalidSampleRate);
        }
        self.sample_rate_hz = sample_rate_hz;
        self.ch_a.configure(&self.config, sample_rate_hz);
        self.ch_b.configure(&self.config, sample_rate_hz);
        self.ms_matrix
            .configure(self.config.mono_maker_hz, sample_rate_hz);
        self.input_gain_sm.set_time_ms(12.0_f32, sample_rate_hz);
        self.output_gain_sm.set_time_ms(12.0_f32, sample_rate_hz);
        self.dry_wet_sm.set_time_ms(10.0_f32, sample_rate_hz);
        self.width_sm.set_time_ms(15.0_f32, sample_rate_hz);
        self.meter_coeff = one_pole_coeff_ms(80.0_f32, sample_rate_hz);
        self.dc_est_coeff = one_pole_coeff_ms(120.0_f32, sample_rate_hz);
        Ok(())
    }

    pub fn set_time_constant(&mut self, preset: TimeConstantPreset) {
        self.config.time_constant = preset;
        self.ch_a.envelope.configure(preset, self.sample_rate_hz);
        self.ch_b.envelope.configure(preset, self.sample_rate_hz);
    }

    pub fn set_topology(&mut self, topology: ChannelTopology) {
        self.config.topology = topology;
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn reset(&mut self) {
        self.ch_a.reset();
        self.ch_b.reset();
        self.ms_matrix.reset();
        let makeup = Self::compute_auto_makeup_db(&self.config);
        self.input_gain_sm
            .snap(db_to_lin(self.config.input_gain_db));
        self.output_gain_sm
            .snap(db_to_lin(self.config.output_gain_db + makeup));
        self.dry_wet_sm.snap(self.config.dry_wet);
        self.width_sm.snap(self.config.stereo_width);
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.in_rms_sq = 0.0_f32;
        self.out_rms_sq = 0.0_f32;
        self.in_peak = 0.0_f32;
        self.out_peak = 0.0_f32;
        self.dc_est = 0.0_f32;
        self.clipped_samples = 0;
        self.ch_a.transformer.peak_flux_util = 0.0_f32;
        self.ch_b.transformer.peak_flux_util = 0.0_f32;
    }

    #[inline]
    pub fn process_sample_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left);
        let dry_r = sanitize_f32(right);

        if self.config.bypassed {
            self.update_meters(dry_l, dry_r, dry_l, dry_r);
            return (dry_l, dry_r);
        }

        let in_gain = self
            .input_gain_sm
            .next(db_to_lin(self.config.input_gain_db));
        let makeup_db = Self::compute_auto_makeup_db(&self.config);
        let out_gain = self
            .output_gain_sm
            .next(db_to_lin(self.config.output_gain_db + makeup_db));
        let dry_wet = self.dry_wet_sm.next(self.config.dry_wet);
        let width = self.width_sm.next(self.config.stereo_width);

        let headroom_lin = db_to_lin(self.config.headroom_db);
        let inv_headroom = if headroom_lin > TINY_EPS {
            1.0_f32 / headroom_lin
        } else {
            1.0_f32
        };

        let in_l = dry_l * in_gain;
        let in_r = dry_r * in_gain;
        let sc_weight_l = clamp_f32(1.0_f32 - self.config.sidechain_balance, 0.0_f32, 2.0_f32);
        let sc_weight_r = clamp_f32(1.0_f32 + self.config.sidechain_balance, 0.0_f32, 2.0_f32);

        let curve_a = VariMuGainCurve::new(
            self.config.threshold_db,
            self.config.max_ratio,
            self.config.knee_width_db,
            self.config.bias_voltage_v,
        );
        let side_thresh = clamp_f32(
            self.config.threshold_db + self.config.side_threshold_offset_db,
            MIN_THRESHOLD_DB,
            MAX_THRESHOLD_DB,
        );
        let curve_b = VariMuGainCurve::new(
            side_thresh,
            self.config.max_ratio,
            self.config.knee_width_db,
            self.config.bias_voltage_v,
        );

        let (wet_l, wet_r) = match self.config.topology {
            ChannelTopology::StereoLinked => {
                let sc_a = self.ch_a.detector.detect_db(in_l * sc_weight_l);
                let sc_b = self.ch_b.detector.detect_db(in_r * sc_weight_r);
                let linked_db = max_f32(sc_a, sc_b);
                let (target_gr, ratio) = curve_a.gain_reduction_db(linked_db);
                let gr_db = self.ch_a.envelope.process(target_gr);
                let _ = self.ch_b.envelope.process(target_gr);
                self.ch_a.last_gr_db = gr_db;
                self.ch_b.last_gr_db = gr_db;
                self.ch_a.last_ratio = ratio;
                self.ch_b.last_ratio = ratio;

                let gain_lin = db_to_lin(-gr_db);
                let sat_l = self.ch_a.process_saturation(
                    in_l * gain_lin * headroom_lin * inv_headroom,
                    gr_db,
                    self.config.transformer_enabled,
                );
                let sat_r = self.ch_b.process_saturation(
                    in_r * gain_lin * headroom_lin * inv_headroom,
                    gr_db,
                    self.config.transformer_enabled,
                );
                let (m, s) = MidSideMatrix::encode(sat_l, sat_r);
                let (wm, ws) = self.ms_matrix.apply_width_and_mono(m, s, width);
                MidSideMatrix::decode(wm, ws)
            }
            ChannelTopology::DualMono => {
                let sc_a = self.ch_a.detector.detect_db(in_l * sc_weight_l);
                let sc_b = self.ch_b.detector.detect_db(in_r * sc_weight_r);
                let (tgr_a, ratio_a) = curve_a.gain_reduction_db(sc_a);
                let (tgr_b, ratio_b) = curve_a.gain_reduction_db(sc_b);
                let gr_a = self.ch_a.envelope.process(tgr_a);
                let gr_b = self.ch_b.envelope.process(tgr_b);
                self.ch_a.last_gr_db = gr_a;
                self.ch_b.last_gr_db = gr_b;
                self.ch_a.last_ratio = ratio_a;
                self.ch_b.last_ratio = ratio_b;

                let sat_l = self.ch_a.process_saturation(
                    in_l * db_to_lin(-gr_a),
                    gr_a,
                    self.config.transformer_enabled,
                );
                let sat_r = self.ch_b.process_saturation(
                    in_r * db_to_lin(-gr_b),
                    gr_b,
                    self.config.transformer_enabled,
                );
                let (m, s) = MidSideMatrix::encode(sat_l, sat_r);
                let (wm, ws) = self.ms_matrix.apply_width_and_mono(m, s, width);
                MidSideMatrix::decode(wm, ws)
            }
            ChannelTopology::MidSideIndependent => {
                let (mid, side) = MidSideMatrix::encode(in_l, in_r);
                let sc_m = self.ch_a.detector.detect_db(mid * sc_weight_l);
                let sc_s = self.ch_b.detector.detect_db(side * sc_weight_r);
                let (tgr_m, ratio_m) = curve_a.gain_reduction_db(sc_m);
                let (tgr_s, ratio_s) = curve_b.gain_reduction_db(sc_s);
                let gr_m = self.ch_a.envelope.process(tgr_m);
                let gr_s = self.ch_b.envelope.process(tgr_s);
                self.ch_a.last_gr_db = gr_m;
                self.ch_b.last_gr_db = gr_s;
                self.ch_a.last_ratio = ratio_m;
                self.ch_b.last_ratio = ratio_s;

                let sat_m = self.ch_a.process_saturation(
                    mid * db_to_lin(-gr_m),
                    gr_m,
                    self.config.transformer_enabled,
                );
                let sat_s = self.ch_b.process_saturation(
                    side * db_to_lin(-gr_s),
                    gr_s,
                    self.config.transformer_enabled,
                );
                let (wm, ws) = self.ms_matrix.apply_width_and_mono(sat_m, sat_s, width);
                MidSideMatrix::decode(wm, ws)
            }
            ChannelTopology::MidOnly => {
                let (mid, side) = MidSideMatrix::encode(in_l, in_r);
                let sc_m = self.ch_a.detector.detect_db(mid);
                let (tgr_m, ratio_m) = curve_a.gain_reduction_db(sc_m);
                let gr_m = self.ch_a.envelope.process(tgr_m);
                self.ch_a.last_gr_db = gr_m;
                self.ch_b.last_gr_db = 0.0_f32;
                self.ch_a.last_ratio = ratio_m;
                self.ch_b.last_ratio = 1.0_f32;

                let sat_m = self.ch_a.process_saturation(
                    mid * db_to_lin(-gr_m),
                    gr_m,
                    self.config.transformer_enabled,
                );
                let (wm, ws) = self.ms_matrix.apply_width_and_mono(sat_m, side, width);
                MidSideMatrix::decode(wm, ws)
            }
            ChannelTopology::SideOnly => {
                let (mid, side) = MidSideMatrix::encode(in_l, in_r);
                let sc_s = self.ch_b.detector.detect_db(side);
                let (tgr_s, ratio_s) = curve_b.gain_reduction_db(sc_s);
                let gr_s = self.ch_b.envelope.process(tgr_s);
                self.ch_a.last_gr_db = 0.0_f32;
                self.ch_b.last_gr_db = gr_s;
                self.ch_a.last_ratio = 1.0_f32;
                self.ch_b.last_ratio = ratio_s;

                let sat_s = self.ch_b.process_saturation(
                    side * db_to_lin(-gr_s),
                    gr_s,
                    self.config.transformer_enabled,
                );
                let (wm, ws) = self.ms_matrix.apply_width_and_mono(mid, sat_s, width);
                MidSideMatrix::decode(wm, ws)
            }
        };

        let out_l = sanitize_f32(dry_l * (1.0_f32 - dry_wet) + (wet_l * out_gain) * dry_wet);
        let out_r = sanitize_f32(dry_r * (1.0_f32 - dry_wet) + (wet_r * out_gain) * dry_wet);
        self.update_meters(dry_l, dry_r, out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), VariMuError> {
        if left.is_empty() || right.is_empty() {
            return Err(VariMuError::EmptyBlock);
        }
        if left.len() != right.len() {
            return Err(VariMuError::BufferLengthMismatch);
        }
        if left.len() > MAX_BLOCK_SAMPLES {
            return Err(VariMuError::BlockTooLarge);
        }
        for i in 0..left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(VariMuError::NonFiniteSample);
            }
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample_pair(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buffer: &mut [f32]) -> Result<(), VariMuError> {
        if buffer.is_empty() {
            return Err(VariMuError::EmptyBlock);
        }
        if !buffer.len().is_multiple_of(2) {
            return Err(VariMuError::BufferLengthMismatch);
        }
        let frames = buffer.len() / 2;
        if frames > MAX_BLOCK_SAMPLES {
            return Err(VariMuError::BlockTooLarge);
        }
        for s in buffer.iter() {
            if !s.is_finite() {
                return Err(VariMuError::NonFiniteSample);
            }
        }
        for frame in 0..frames {
            let idx = frame * 2;
            let (ol, or) = self.process_sample_pair(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
        }
        Ok(())
    }

    #[inline]
    fn update_meters(&mut self, in_l: f32, in_r: f32, out_l: f32, out_r: f32) {
        let in_energy = 0.5_f32 * (in_l * in_l + in_r * in_r);
        let out_energy = 0.5_f32 * (out_l * out_l + out_r * out_r);
        self.in_rms_sq =
            flush_denormal(self.in_rms_sq + self.meter_coeff * (in_energy - self.in_rms_sq));
        self.out_rms_sq =
            flush_denormal(self.out_rms_sq + self.meter_coeff * (out_energy - self.out_rms_sq));

        let in_pk = max_f32(abs_f32(in_l), abs_f32(in_r));
        let out_pk = max_f32(abs_f32(out_l), abs_f32(out_r));
        if in_pk > self.in_peak {
            self.in_peak = in_pk;
        }
        if out_pk > self.out_peak {
            self.out_peak = out_pk;
        }
        if out_pk > 1.0_f32 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        let dc_inst = 0.5_f32 * (out_l + out_r);
        self.dc_est = flush_denormal(self.dc_est + self.dc_est_coeff * (dc_inst - self.dc_est));
    }

    pub fn meters(&self) -> MeterSnapshot {
        let (gr_l, gr_r, gr_m, gr_s) = match self.config.topology {
            ChannelTopology::StereoLinked | ChannelTopology::DualMono => {
                (self.ch_a.last_gr_db, self.ch_b.last_gr_db, 0.0_f32, 0.0_f32)
            }
            ChannelTopology::MidSideIndependent
            | ChannelTopology::MidOnly
            | ChannelTopology::SideOnly => {
                (0.0_f32, 0.0_f32, self.ch_a.last_gr_db, self.ch_b.last_gr_db)
            }
        };
        MeterSnapshot {
            gr_left_db: gr_l,
            gr_right_db: gr_r,
            gr_mid_db: gr_m,
            gr_side_db: gr_s,
            input_rms_db: lin_to_db(sqrt_f32(self.in_rms_sq)),
            output_rms_db: lin_to_db(sqrt_f32(self.out_rms_sq)),
            input_peak_db: lin_to_db(self.in_peak),
            output_peak_db: lin_to_db(self.out_peak),
            core_flux_peak: max_f32(
                self.ch_a.transformer.peak_flux_util,
                self.ch_b.transformer.peak_flux_util,
            ),
            effective_ratio_avg: 0.5_f32 * (self.ch_a.last_ratio + self.ch_b.last_ratio),
            program_release_blend: 0.5_f32
                * (self.ch_a.envelope.effective_blend + self.ch_b.envelope.effective_blend),
            dc_offset_estimate: self.dc_est,
            clipped_samples: self.clipped_samples,
        }
    }

    pub fn transfer_curve_db(&self, input_dbfs: f32) -> f32 {
        let curve = VariMuGainCurve::new(
            self.config.threshold_db,
            self.config.max_ratio,
            self.config.knee_width_db,
            self.config.bias_voltage_v,
        );
        let driven_db = input_dbfs + self.config.input_gain_db;
        let (gr_db, _) = curve.gain_reduction_db(driven_db);
        let makeup = Self::compute_auto_makeup_db(&self.config);
        driven_db - gr_db + self.config.output_gain_db + makeup
    }

    pub fn effective_ratio_at_db(&self, input_dbfs: f32) -> f32 {
        let curve = VariMuGainCurve::new(
            self.config.threshold_db,
            self.config.max_ratio,
            self.config.knee_width_db,
            self.config.bias_voltage_v,
        );
        curve.progressive_ratio(input_dbfs + self.config.input_gain_db)
    }

    pub fn estimate_harmonics(&self, level_dbfs: f32, freq_hz: f32) -> HarmonicBreakdown {
        let amp = db_to_lin(level_dbfs) * db_to_lin(self.config.input_gain_db);
        let (even_base, odd_base, _, _) = self.config.tube_voicing.parameters();
        let (_, core_harm, core_asym, _, _) = self.config.core_material.profile();
        let lf_weight = clamp_f32(
            self.config.core_flux_cutoff_hz / max_f32(freq_hz, 15.0_f32),
            0.05_f32,
            2.5_f32,
        );
        let core_drive = if self.config.transformer_enabled {
            self.config.core_saturation * db_to_lin(self.config.transformer_drive_db) * 0.25_f32
        } else {
            0.0_f32
        };

        let fundamental = max_f32(amp, TINY_EPS);
        let h2_even = fundamental
            * amp
            * (even_base * self.config.tube_asymmetry + core_asym * core_drive * lf_weight);
        let h3_odd =
            fundamental * amp * amp * (odd_base * 0.35_f32 + core_harm * core_drive * lf_weight);
        let h4_even = h2_even * clamp_f32(0.18_f32 * amp + 0.10_f32 * core_drive, 0.0_f32, 0.5_f32);
        let h5_odd = h3_odd
            * clamp_f32(
                0.24_f32 * amp + 0.14_f32 * core_drive * lf_weight,
                0.0_f32,
                0.55_f32,
            );
        let harm_rss =
            sqrt_f32(h2_even * h2_even + h3_odd * h3_odd + h4_even * h4_even + h5_odd * h5_odd);
        let thd_percent = clamp_f32((harm_rss / fundamental) * 100.0_f32, 0.0_f32, 100.0_f32);

        HarmonicBreakdown {
            fundamental,
            h2_even,
            h3_odd,
            h4_even,
            h5_odd,
            thd_percent,
        }
    }
}

#[cfg(test)]
mod tests;
