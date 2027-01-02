#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_BLOCK_SIZE: usize = 4_096;
const MAX_CHANNELS: usize = 2;
const METER_RING_CAPACITY: usize = 128;
const PRESET_COUNT: usize = 8;
const TRANSFER_CURVE_POINTS: usize = 33;
const RELEASE_PROFILE_POINTS: usize = 64;
const OVERSAMPLE_TAP_COUNT: usize = 15;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN10_F64: f64 = 0.434_294_481_903_251_8;
const DENORMAL_GUARD_F32: f32 = 1.0e-24;
const DENORMAL_GUARD_F64: f64 = 1.0e-30;
const SILENCE_FLOOR_LIN: f64 = 1.0e-7;
const SILENCE_FLOOR_DB: f32 = -140.0;
const MAX_GR_DB: f32 = 40.0;
const MIN_PEAK_REDUCTION: f32 = 0.0;
const MAX_PEAK_REDUCTION: f32 = 100.0;
const MIN_GAIN_DB: f32 = -12.0;
const MAX_GAIN_DB: f32 = 40.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_SC_HPF_HZ: f32 = 20.0;
const MAX_SC_HPF_HZ: f32 = 500.0;
const MIN_TEMP_C: f32 = 0.0;
const MAX_TEMP_C: f32 = 60.0;
const NOMINAL_TEMP_C: f32 = 25.0;

const HALFBAND_COEFFS: [f64; OVERSAMPLE_TAP_COUNT] = [
    -0.002_609, 0.0, 0.015_948, 0.0, -0.060_441, 0.0, 0.297_102, 0.5, 0.297_102, 0.0, -0.060_441,
    0.0, 0.015_948, 0.0, -0.002_609,
];

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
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
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    max_f32(lo, min_f32(hi, x))
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    max_f64(lo, min_f64(hi, x))
}

#[inline]
fn is_finite_f32(x: f32) -> bool {
    x.is_finite()
}

#[inline]
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
pub fn flush_denormal_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_GUARD_F32 {
        0.0
    } else {
        x
    }
}

#[inline]
fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_GUARD_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn ldexp_pow2_f64(exp_int: i32) -> f64 {
    let clamped = if exp_int < -1022 {
        -1022
    } else if exp_int > 1023 {
        1023
    } else {
        exp_int
    };
    let bits = ((clamped + 1023) as u64) << 52;
    f64::from_bits(bits)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let bits = x.to_bits();
    let shifted = (bits >> 1) + (0x3ff_u64 << 51);
    let init = f64::from_bits(shifted);
    if init.is_finite() && init > 0.0 {
        guess = init;
    }
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[inline]
pub fn sqrt_f32(x: f32) -> f32 {
    sqrt_f64(x as f64) as f32
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    let cx = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(cx * INV_LN2_F64 + 0.5);
    let k = k_f as i32;
    let r = cx - k_f * LN2_F64;
    let r2 = r * r;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0)))))));
    let _ = r2;
    poly * ldexp_pow2_f64(k)
}

#[inline]
pub fn exp_f32(x: f32) -> f32 {
    exp_f64(x as f64) as f32
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i32;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (0x3ff_u64 << 52));
    let mut exp = exp_biased - 1023;
    if mant > core::f64::consts::SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let sum = t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0))))));
    2.0 * sum + (exp as f64) * LN2_F64
}

fn pow_f64(base: f64, exponent: f64) -> f64 {
    if !base.is_finite() || !exponent.is_finite() {
        return 0.0;
    }
    if base <= 0.0 {
        return if exponent == 0.0 { 1.0 } else { 0.0 };
    }
    exp_f64(exponent * ln_f64(base))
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
fn db_to_lin_f64(db: f64) -> f64 {
    if db <= SILENCE_FLOOR_DB as f64 {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
fn lin_to_db_f64(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(lin), SILENCE_FLOOR_LIN);
    max_f64(SILENCE_FLOOR_DB as f64, 20.0 * log10_f64(safe))
}

#[inline]
pub fn db_to_lin_f32(db: f32) -> f32 {
    db_to_lin_f64(db as f64) as f32
}

#[inline]
fn lin_to_db_f32(lin: f32) -> f32 {
    lin_to_db_f64(lin as f64) as f32
}

fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let wrapped = x - floor_f64((x + PI_F64) / TAU_F64) * TAU_F64;
    let y = if wrapped > PI_F64 * 0.5 {
        PI_F64 - wrapped
    } else if wrapped < -PI_F64 * 0.5 {
        -PI_F64 - wrapped
    } else {
        wrapped
    };
    let y2 = y * y;
    y * (1.0
        - y2 * (1.0 / 6.0
            - y2 * (1.0 / 120.0
                - y2 * (1.0 / 5_040.0 - y2 * (1.0 / 362_880.0 - y2 / 39_916_800.0)))))
}

#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI_F64 * 0.5)
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x > 4.5 {
        return 1.0;
    }
    if x < -4.5 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
fn one_pole_alpha_from_ms(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau = max_f64(time_ms * 0.001, 1.0e-5);
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    exp_f64(-1.0 / (tau * sr))
}

#[inline]
fn one_pole_alpha_from_hz(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let fc = clamp_f64(cutoff_hz, 1.0, sr * 0.45);
    exp_f64(-TAU_F64 * fc / sr)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpticalLa2aError {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidParameter,
    InvalidChannelCount,
    BufferMismatch,
    BufferTooLarge,
    PresetOutOfRange,
    SnapshotEmpty,
    InternalStateInvalid,
}

impl OpticalLa2aError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出有效范围（8000 至 384000 Hz）",
            Self::InvalidBlockSize => "音频块大小无效或超过最大容量 4096",
            Self::InvalidParameter => "参数值无效或超出允许范围",
            Self::InvalidChannelCount => "声道数量不受支持（仅支持单声道或立体声）",
            Self::BufferMismatch => "输入与输出缓冲区长度不一致",
            Self::BufferTooLarge => "缓冲区长度超出单次处理上限",
            Self::PresetOutOfRange => "预设索引超出内置预设范围（0 至 7）",
            Self::SnapshotEmpty => "目标参数快照为空，无法执行恢复操作",
            Self::InternalStateInvalid => "内部 DSP 状态异常，检测到非有限数值",
        }
    }
}

impl fmt::Display for OpticalLa2aError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpticalMode {
    Compress,
    Limit,
}

impl OpticalMode {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::Compress => "压缩模式（约 3:1 软拐点）",
            Self::Limit => "限幅模式（广播高压缩比）",
        }
    }

    fn effective_ratio(&self) -> f64 {
        match self {
            Self::Compress => 3.0,
            Self::Limit => 18.0,
        }
    }

    fn knee_width_db(&self) -> f64 {
        match self {
            Self::Compress => 12.0,
            Self::Limit => 4.5,
        }
    }

    fn el_drive_boost(&self) -> f64 {
        match self {
            Self::Compress => 1.0,
            Self::Limit => 1.68,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedRms,
    DualMono,
    MidSide,
}

impl StereoLinkMode {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::LinkedMax => "立体声峰值联动",
            Self::LinkedRms => "立体声均方根联动",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧声道耦合",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainDetectorMode {
    Peak,
    Rms,
    HybridPeakRms,
}

impl SidechainDetectorMode {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "均方根检波",
            Self::HybridPeakRms => "峰均混合检波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TubeVoicingMode {
    Classic12Ax7,
    Warm6Aq5,
    ModernClean,
    VintageAged,
}

impl TubeVoicingMode {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::Classic12Ax7 => "经典 12AX7 电子管",
            Self::Warm6Aq5 => "温暖 6AQ5 出力管",
            Self::ModernClean => "现代透明低失真",
            Self::VintageAged => "复古老化变压器",
        }
    }

    fn drive_scale(&self) -> f64 {
        match self {
            Self::Classic12Ax7 => 0.28,
            Self::Warm6Aq5 => 0.44,
            Self::ModernClean => 0.08,
            Self::VintageAged => 0.56,
        }
    }

    fn even_bias(&self) -> f64 {
        match self {
            Self::Classic12Ax7 => 0.09,
            Self::Warm6Aq5 => 0.16,
            Self::ModernClean => 0.02,
            Self::VintageAged => 0.21,
        }
    }

    fn transformer_sat(&self) -> f64 {
        match self {
            Self::Classic12Ax7 => 0.18,
            Self::Warm6Aq5 => 0.31,
            Self::ModernClean => 0.04,
            Self::VintageAged => 0.38,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T4bCellRevision {
    Standard1965,
    FastBroadcast,
    SlowMastering,
    AgedDualStage,
}

impl T4bCellRevision {
    pub fn name_zh(&self) -> &'static str {
        match self {
            Self::Standard1965 => "标准 1965 年 T4B 光敏单元",
            Self::FastBroadcast => "快速广播 T4B 光敏单元",
            Self::SlowMastering => "慢速母带 T4B 光敏单元",
            Self::AgedDualStage => "老化双阶段记忆 T4B 单元",
        }
    }

    fn profile(&self) -> T4bPhysicsProfile {
        match self {
            Self::Standard1965 => T4bPhysicsProfile {
                attack_ms: 10.0,
                attack_secondary_ms: 28.0,
                fast_release_ms: 60.0,
                slow_release_ms: 1_200.0,
                deep_memory_release_ms: 4_800.0,
                memory_charge_ms: 320.0,
                memory_discharge_ms: 2_600.0,
                cds_gamma: 0.78,
                el_knee: 0.12,
                sensitivity: 1.0,
            },
            Self::FastBroadcast => T4bPhysicsProfile {
                attack_ms: 4.5,
                attack_secondary_ms: 14.0,
                fast_release_ms: 38.0,
                slow_release_ms: 520.0,
                deep_memory_release_ms: 1_800.0,
                memory_charge_ms: 190.0,
                memory_discharge_ms: 1_250.0,
                cds_gamma: 0.86,
                el_knee: 0.09,
                sensitivity: 1.12,
            },
            Self::SlowMastering => T4bPhysicsProfile {
                attack_ms: 16.0,
                attack_secondary_ms: 46.0,
                fast_release_ms: 95.0,
                slow_release_ms: 2_100.0,
                deep_memory_release_ms: 7_500.0,
                memory_charge_ms: 480.0,
                memory_discharge_ms: 4_100.0,
                cds_gamma: 0.72,
                el_knee: 0.15,
                sensitivity: 0.94,
            },
            Self::AgedDualStage => T4bPhysicsProfile {
                attack_ms: 12.5,
                attack_secondary_ms: 36.0,
                fast_release_ms: 72.0,
                slow_release_ms: 1_750.0,
                deep_memory_release_ms: 9_200.0,
                memory_charge_ms: 260.0,
                memory_discharge_ms: 5_200.0,
                cds_gamma: 0.74,
                el_knee: 0.14,
                sensitivity: 0.96,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct T4bPhysicsProfile {
    attack_ms: f64,
    attack_secondary_ms: f64,
    fast_release_ms: f64,
    slow_release_ms: f64,
    deep_memory_release_ms: f64,
    memory_charge_ms: f64,
    memory_discharge_ms: f64,
    cds_gamma: f64,
    el_knee: f64,
    sensitivity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
}

impl OversamplingFactor {
    pub fn multiplier(&self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterId {
    PeakReduction,
    GainDb,
    R37Emphasis,
    ScHpfHz,
    Mix,
    OutputTrimDb,
    TubeDrive,
    MemoryAmount,
    AgingAmount,
    AmbientTempC,
    HeadroomDb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalLa2aParams {
    pub peak_reduction: f32,
    pub gain_db: f32,
    pub r37_emphasis: f32,
    pub sc_hpf_hz: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub tube_drive: f32,
    pub memory_amount: f32,
    pub aging_amount: f32,
    pub ambient_temp_c: f32,
    pub headroom_db: f32,
    pub mode: OpticalMode,
    pub stereo_link: StereoLinkMode,
    pub detector_mode: SidechainDetectorMode,
    pub tube_voicing: TubeVoicingMode,
    pub cell_revision: T4bCellRevision,
    pub oversampling: OversamplingFactor,
    pub bypass: bool,
    pub use_external_sidechain: bool,
    pub safety_limiter: bool,
    pub dc_block_enabled: bool,
}

impl Default for OpticalLa2aParams {
    fn default() -> Self {
        Self {
            peak_reduction: 35.0,
            gain_db: 8.0,
            r37_emphasis: 0.45,
            sc_hpf_hz: 60.0,
            mix: 1.0,
            output_trim_db: 0.0,
            tube_drive: 0.25,
            memory_amount: 0.72,
            aging_amount: 0.15,
            ambient_temp_c: NOMINAL_TEMP_C,
            headroom_db: -18.0,
            mode: OpticalMode::Compress,
            stereo_link: StereoLinkMode::LinkedMax,
            detector_mode: SidechainDetectorMode::HybridPeakRms,
            tube_voicing: TubeVoicingMode::Classic12Ax7,
            cell_revision: T4bCellRevision::Standard1965,
            oversampling: OversamplingFactor::X1,
            bypass: false,
            use_external_sidechain: false,
            safety_limiter: true,
            dc_block_enabled: true,
        }
    }
}

impl OpticalLa2aParams {
    pub fn validate(&self) -> Result<(), OpticalLa2aError> {
        if !is_finite_f32(self.peak_reduction)
            || self.peak_reduction < MIN_PEAK_REDUCTION
            || self.peak_reduction > MAX_PEAK_REDUCTION
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.gain_db) || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.r37_emphasis) || self.r37_emphasis < 0.0 || self.r37_emphasis > 1.0 {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.sc_hpf_hz)
            || self.sc_hpf_hz < MIN_SC_HPF_HZ
            || self.sc_hpf_hz > MAX_SC_HPF_HZ
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.mix) || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.output_trim_db)
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.tube_drive) || self.tube_drive < 0.0 || self.tube_drive > 1.0 {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.memory_amount)
            || self.memory_amount < 0.0
            || self.memory_amount > 1.0
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.aging_amount) || self.aging_amount < 0.0 || self.aging_amount > 1.0 {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.ambient_temp_c)
            || self.ambient_temp_c < MIN_TEMP_C
            || self.ambient_temp_c > MAX_TEMP_C
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        if !is_finite_f32(self.headroom_db) || self.headroom_db < -36.0 || self.headroom_db > -6.0 {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        Ok(())
    }

    pub fn get_scalar(&self, id: ParameterId) -> f32 {
        match id {
            ParameterId::PeakReduction => self.peak_reduction,
            ParameterId::GainDb => self.gain_db,
            ParameterId::R37Emphasis => self.r37_emphasis,
            ParameterId::ScHpfHz => self.sc_hpf_hz,
            ParameterId::Mix => self.mix,
            ParameterId::OutputTrimDb => self.output_trim_db,
            ParameterId::TubeDrive => self.tube_drive,
            ParameterId::MemoryAmount => self.memory_amount,
            ParameterId::AgingAmount => self.aging_amount,
            ParameterId::AmbientTempC => self.ambient_temp_c,
            ParameterId::HeadroomDb => self.headroom_db,
        }
    }

    pub fn set_scalar(&mut self, id: ParameterId, value: f32) -> Result<(), OpticalLa2aError> {
        let mut candidate = *self;
        match id {
            ParameterId::PeakReduction => candidate.peak_reduction = value,
            ParameterId::GainDb => candidate.gain_db = value,
            ParameterId::R37Emphasis => candidate.r37_emphasis = value,
            ParameterId::ScHpfHz => candidate.sc_hpf_hz = value,
            ParameterId::Mix => candidate.mix = value,
            ParameterId::OutputTrimDb => candidate.output_trim_db = value,
            ParameterId::TubeDrive => candidate.tube_drive = value,
            ParameterId::MemoryAmount => candidate.memory_amount = value,
            ParameterId::AgingAmount => candidate.aging_amount = value,
            ParameterId::AmbientTempC => candidate.ambient_temp_c = value,
            ParameterId::HeadroomDb => candidate.headroom_db = value,
        }
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        Self {
            peak_reduction: clamp_f32(
                if is_finite_f32(self.peak_reduction) {
                    self.peak_reduction
                } else {
                    35.0
                },
                MIN_PEAK_REDUCTION,
                MAX_PEAK_REDUCTION,
            ),
            gain_db: clamp_f32(
                if is_finite_f32(self.gain_db) {
                    self.gain_db
                } else {
                    8.0
                },
                MIN_GAIN_DB,
                MAX_GAIN_DB,
            ),
            r37_emphasis: clamp_f32(
                if is_finite_f32(self.r37_emphasis) {
                    self.r37_emphasis
                } else {
                    0.45
                },
                0.0,
                1.0,
            ),
            sc_hpf_hz: clamp_f32(
                if is_finite_f32(self.sc_hpf_hz) {
                    self.sc_hpf_hz
                } else {
                    60.0
                },
                MIN_SC_HPF_HZ,
                MAX_SC_HPF_HZ,
            ),
            mix: clamp_f32(
                if is_finite_f32(self.mix) {
                    self.mix
                } else {
                    1.0
                },
                0.0,
                1.0,
            ),
            output_trim_db: clamp_f32(
                if is_finite_f32(self.output_trim_db) {
                    self.output_trim_db
                } else {
                    0.0
                },
                MIN_TRIM_DB,
                MAX_TRIM_DB,
            ),
            tube_drive: clamp_f32(
                if is_finite_f32(self.tube_drive) {
                    self.tube_drive
                } else {
                    0.25
                },
                0.0,
                1.0,
            ),
            memory_amount: clamp_f32(
                if is_finite_f32(self.memory_amount) {
                    self.memory_amount
                } else {
                    0.72
                },
                0.0,
                1.0,
            ),
            aging_amount: clamp_f32(
                if is_finite_f32(self.aging_amount) {
                    self.aging_amount
                } else {
                    0.15
                },
                0.0,
                1.0,
            ),
            ambient_temp_c: clamp_f32(
                if is_finite_f32(self.ambient_temp_c) {
                    self.ambient_temp_c
                } else {
                    NOMINAL_TEMP_C
                },
                MIN_TEMP_C,
                MAX_TEMP_C,
            ),
            headroom_db: clamp_f32(
                if is_finite_f32(self.headroom_db) {
                    self.headroom_db
                } else {
                    -18.0
                },
                -36.0,
                -6.0,
            ),
            ..*self
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl ParamSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha: one_pole_alpha_from_ms(smoothing_ms, sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, smoothing_ms: f64, sample_rate_hz: f64) {
        self.alpha = one_pole_alpha_from_ms(smoothing_ms, sample_rate_hz);
    }

    fn set_target(&mut self, value: f64) {
        self.target = value;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = self.target + self.alpha * (self.current - self.target);
        self.current = flush_denormal_f64(self.current);
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    x1: f64,
    y1: f64,
    r: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            r: clamp_f64(1.0 - (TAU_F64 * 12.0 / sample_rate_hz), 0.9, 0.9999),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.r = clamp_f64(1.0 - (TAU_F64 * 12.0 / sample_rate_hz), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = flush_denormal_f64(x);
        self.y1 = flush_denormal_f64(y);
        self.y1
    }
}

#[derive(Clone, Copy, Debug)]
struct SidechainBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl SidechainBiquad {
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

    fn configure_highpass(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let fc = clamp_f64(cutoff_hz, 10.0, sr * 0.45);
        let w0 = TAU_F64 * fc / sr;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * max_f64(q, 0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w0)) * inv_a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn configure_high_shelf(&mut self, cutoff_hz: f64, gain_db: f64, sample_rate_hz: f64) {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let fc = clamp_f64(cutoff_hz, 200.0, sr * 0.42);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU_F64 * fc / sr;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 * 0.5 * sqrt_f64(2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / max_f64(a0, 1.0e-9);
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) * inv_a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal_f64(self.b2 * x - self.a2 * y);
        flush_denormal_f64(y)
    }

    fn is_finite(&self) -> bool {
        is_finite_f64(self.z1) && is_finite_f64(self.z2)
    }
}

#[derive(Clone, Copy, Debug)]
struct HalfbandFirState {
    buf: [f64; OVERSAMPLE_TAP_COUNT],
    index: usize,
}

impl HalfbandFirState {
    fn new() -> Self {
        Self {
            buf: [0.0; OVERSAMPLE_TAP_COUNT],
            index: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; OVERSAMPLE_TAP_COUNT];
        self.index = 0;
    }

    #[inline]
    fn process(&mut self, sample: f64) -> f64 {
        self.buf[self.index] = flush_denormal_f64(sample);
        let mut acc = 0.0;
        let mut read = self.index;
        let mut k = 0;
        while k < OVERSAMPLE_TAP_COUNT {
            acc += self.buf[read] * HALFBAND_COEFFS[k];
            read = if read == 0 {
                OVERSAMPLE_TAP_COUNT - 1
            } else {
                read - 1
            };
            k += 1;
        }
        self.index += 1;
        if self.index >= OVERSAMPLE_TAP_COUNT {
            self.index = 0;
        }
        flush_denormal_f64(acc)
    }

    fn is_finite(&self) -> bool {
        let mut i = 0;
        while i < OVERSAMPLE_TAP_COUNT {
            if !is_finite_f64(self.buf[i]) {
                return false;
            }
            i += 1;
        }
        true
    }
}

#[derive(Clone, Copy, Debug)]
struct TubeHarmonicStage {
    post_lp_z1: f64,
    post_lp_alpha: f64,
    last_thd_estimate: f64,
}

impl TubeHarmonicStage {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            post_lp_z1: 0.0,
            post_lp_alpha: one_pole_alpha_from_hz(19_500.0, sample_rate_hz),
            last_thd_estimate: 0.0,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64) {
        self.post_lp_alpha = one_pole_alpha_from_hz(19_500.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.post_lp_z1 = 0.0;
        self.last_thd_estimate = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, drive: f64, voicing: TubeVoicingMode) -> f64 {
        let drive_gain = 1.0 + clamp_f64(drive, 0.0, 1.0) * voicing.drive_scale() * 2.2;
        if drive_gain <= 1.0001 {
            self.last_thd_estimate = 0.0;
            return x;
        }
        let bias = voicing.even_bias() * clamp_f64(drive, 0.0, 1.0);
        let x_driven = x * drive_gain;
        let tube_asym = tanh_f64(x_driven + bias) - tanh_f64(bias);
        let xfmr = voicing.transformer_sat() * clamp_f64(drive, 0.0, 1.0);
        let x_xfmr = tube_asym - xfmr * 0.14 * tube_asym * tube_asym * tube_asym;
        let norm = 1.0 / max_f64(drive_gain * 0.96, 1.0);
        let wet = x_xfmr * norm;
        self.post_lp_z1 = flush_denormal_f64(wet + self.post_lp_alpha * (self.post_lp_z1 - wet));
        let diff = abs_f64(self.post_lp_z1 - x);
        let denom = max_f64(abs_f64(x), 1.0e-4);
        self.last_thd_estimate = clamp_f64(diff / denom, 0.0, 1.0);
        self.post_lp_z1
    }

    fn is_finite(&self) -> bool {
        is_finite_f64(self.post_lp_z1) && is_finite_f64(self.last_thd_estimate)
    }
}

#[derive(Clone, Copy, Debug)]
struct T4bPhotocellState {
    el_luminance: f64,
    el_secondary: f64,
    cds_conductance_fast: f64,
    cds_conductance_slow: f64,
    memory_charge: f64,
    last_gr_db: f64,
    last_fast_weight: f64,
    last_slow_weight: f64,
    last_cds_resistance_ratio: f64,
    attack_fast_alpha: f64,
    attack_slow_alpha: f64,
    release_fast_alpha: f64,
    release_slow_alpha: f64,
    release_deep_alpha: f64,
    memory_charge_alpha: f64,
    memory_discharge_alpha: f64,
    profile: T4bPhysicsProfile,
}

impl T4bPhotocellState {
    fn new(revision: T4bCellRevision, sample_rate_hz: f64) -> Self {
        let profile = revision.profile();
        let mut s = Self {
            el_luminance: 0.0,
            el_secondary: 0.0,
            cds_conductance_fast: 0.0,
            cds_conductance_slow: 0.0,
            memory_charge: 0.0,
            last_gr_db: 0.0,
            last_fast_weight: 1.0,
            last_slow_weight: 0.0,
            last_cds_resistance_ratio: 1.0,
            attack_fast_alpha: 0.0,
            attack_slow_alpha: 0.0,
            release_fast_alpha: 0.0,
            release_slow_alpha: 0.0,
            release_deep_alpha: 0.0,
            memory_charge_alpha: 0.0,
            memory_discharge_alpha: 0.0,
            profile,
        };
        s.update_coefficients(revision, sample_rate_hz, 0.15, NOMINAL_TEMP_C);
        s
    }

    fn update_coefficients(
        &mut self,
        revision: T4bCellRevision,
        sample_rate_hz: f64,
        aging_amount: f32,
        ambient_temp_c: f32,
    ) {
        self.profile = revision.profile();
        let aging = clamp_f64(aging_amount as f64, 0.0, 1.0);
        let temp_delta = (clamp_f64(ambient_temp_c as f64, MIN_TEMP_C as f64, MAX_TEMP_C as f64)
            - NOMINAL_TEMP_C as f64)
            / 35.0;
        let aging_slow_factor = 1.0 + aging * 0.45;
        let temp_speed_factor = clamp_f64(1.0 - temp_delta * 0.18, 0.72, 1.32);

        self.attack_fast_alpha = one_pole_alpha_from_ms(
            self.profile.attack_ms * (1.0 + aging * 0.2) * temp_speed_factor,
            sample_rate_hz,
        );
        self.attack_slow_alpha = one_pole_alpha_from_ms(
            self.profile.attack_secondary_ms * aging_slow_factor * temp_speed_factor,
            sample_rate_hz,
        );
        self.release_fast_alpha = one_pole_alpha_from_ms(
            self.profile.fast_release_ms * (1.0 + aging * 0.25) * temp_speed_factor,
            sample_rate_hz,
        );
        self.release_slow_alpha = one_pole_alpha_from_ms(
            self.profile.slow_release_ms * aging_slow_factor * temp_speed_factor,
            sample_rate_hz,
        );
        self.release_deep_alpha = one_pole_alpha_from_ms(
            self.profile.deep_memory_release_ms * aging_slow_factor * temp_speed_factor,
            sample_rate_hz,
        );
        self.memory_charge_alpha =
            one_pole_alpha_from_ms(self.profile.memory_charge_ms, sample_rate_hz);
        self.memory_discharge_alpha = one_pole_alpha_from_ms(
            self.profile.memory_discharge_ms * aging_slow_factor,
            sample_rate_hz,
        );
    }

    fn reset(&mut self) {
        self.el_luminance = 0.0;
        self.el_secondary = 0.0;
        self.cds_conductance_fast = 0.0;
        self.cds_conductance_slow = 0.0;
        self.memory_charge = 0.0;
        self.last_gr_db = 0.0;
        self.last_fast_weight = 1.0;
        self.last_slow_weight = 0.0;
        self.last_cds_resistance_ratio = 1.0;
    }

    #[inline]
    fn step_gr_db(
        &mut self,
        sc_level: f64,
        peak_reduction: f64,
        mode: OpticalMode,
        memory_amount: f64,
        aging_amount: f64,
        headroom_db: f64,
    ) -> f64 {
        let pr_norm = clamp_f64(peak_reduction / 100.0, 0.0, 1.0);
        if pr_norm <= 1.0e-5 {
            self.el_luminance *= self.release_fast_alpha;
            self.el_secondary *= self.release_slow_alpha;
            self.cds_conductance_fast *= self.release_fast_alpha;
            self.cds_conductance_slow *= self.release_slow_alpha;
            self.memory_charge *= self.memory_discharge_alpha;
            self.el_luminance = flush_denormal_f64(self.el_luminance);
            self.el_secondary = flush_denormal_f64(self.el_secondary);
            self.cds_conductance_fast = flush_denormal_f64(self.cds_conductance_fast);
            self.cds_conductance_slow = flush_denormal_f64(self.cds_conductance_slow);
            self.memory_charge = flush_denormal_f64(self.memory_charge);
            self.last_gr_db = 0.0;
            self.last_fast_weight = 1.0;
            self.last_slow_weight = 0.0;
            self.last_cds_resistance_ratio = 1.0;
            return 0.0;
        }

        let sc_db = lin_to_db_f64(sc_level);
        let threshold_db = headroom_db + 16.0 - pr_norm * 48.0;
        let knee = mode.knee_width_db();
        let over_db = sc_db - threshold_db;
        let soft_over = if over_db <= -knee * 0.5 {
            0.0
        } else if over_db >= knee * 0.5 {
            over_db
        } else {
            let x = over_db + knee * 0.5;
            (x * x) / (2.0 * max_f64(knee, 0.1))
        };

        let ratio = mode.effective_ratio();
        let desired_gr_db = soft_over * (1.0 - 1.0 / ratio);
        let drive_factor =
            mode.el_drive_boost() * self.profile.sensitivity * (1.0 - aging_amount * 0.08);
        let el_target = clamp_f64(
            pow_f64(
                max_f64(desired_gr_db / 32.0, 0.0),
                1.0 + self.profile.el_knee,
            ) * drive_factor
                * (0.35 + pr_norm * 1.15),
            0.0,
            2.4,
        );

        let alpha_el_fast = if el_target > self.el_luminance {
            self.attack_fast_alpha
        } else {
            self.release_fast_alpha
        };
        self.el_luminance =
            flush_denormal_f64(el_target + alpha_el_fast * (self.el_luminance - el_target));

        let alpha_el_slow = if self.el_luminance > self.el_secondary {
            self.attack_slow_alpha
        } else {
            self.release_slow_alpha
        };
        self.el_secondary = flush_denormal_f64(
            self.el_luminance + alpha_el_slow * (self.el_secondary - self.el_luminance),
        );

        let charge_target = clamp_f64(self.el_secondary * 1.35, 0.0, 1.0);
        let mem_alpha = if charge_target > self.memory_charge {
            self.memory_charge_alpha
        } else {
            self.memory_discharge_alpha
        };
        self.memory_charge =
            flush_denormal_f64(charge_target + mem_alpha * (self.memory_charge - charge_target));

        let eff_luminance = max_f64(self.el_luminance, 0.0);
        let cds_target = pow_f64(eff_luminance, self.profile.cds_gamma);

        if cds_target > self.cds_conductance_fast {
            self.cds_conductance_fast =
                cds_target + self.attack_fast_alpha * (self.cds_conductance_fast - cds_target);
        } else {
            self.cds_conductance_fast =
                cds_target + self.release_fast_alpha * (self.cds_conductance_fast - cds_target);
        }
        self.cds_conductance_fast = flush_denormal_f64(self.cds_conductance_fast);

        let slow_rel_alpha = self.release_slow_alpha
            + self.memory_charge * (self.release_deep_alpha - self.release_slow_alpha);
        if cds_target > self.cds_conductance_slow {
            self.cds_conductance_slow =
                cds_target + self.attack_slow_alpha * (self.cds_conductance_slow - cds_target);
        } else {
            self.cds_conductance_slow =
                cds_target + slow_rel_alpha * (self.cds_conductance_slow - cds_target);
        }
        self.cds_conductance_slow = flush_denormal_f64(self.cds_conductance_slow);

        let mem_amt = clamp_f64(memory_amount, 0.0, 1.0);
        let slow_weight = clamp_f64((0.18 + self.memory_charge * 0.68) * mem_amt, 0.0, 0.88);
        let fast_weight = 1.0 - slow_weight;
        let combined_conductance =
            fast_weight * self.cds_conductance_fast + slow_weight * self.cds_conductance_slow;

        let resistance_ratio = 1.0 / (1.0 + combined_conductance * 4.2);
        let gr_db_raw = clamp_f64(combined_conductance * 24.5, 0.0, MAX_GR_DB as f64);

        self.last_fast_weight = fast_weight;
        self.last_slow_weight = slow_weight;
        self.last_cds_resistance_ratio = clamp_f64(resistance_ratio, 0.02, 1.0);
        self.last_gr_db = gr_db_raw;
        gr_db_raw
    }

    fn is_finite(&self) -> bool {
        is_finite_f64(self.el_luminance)
            && is_finite_f64(self.el_secondary)
            && is_finite_f64(self.cds_conductance_fast)
            && is_finite_f64(self.cds_conductance_slow)
            && is_finite_f64(self.memory_charge)
            && is_finite_f64(self.last_gr_db)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelDspState {
    dc_blocker: DcBlocker,
    sc_hpf: SidechainBiquad,
    r37_shelf: SidechainBiquad,
    rms_sq: f64,
    rms_alpha: f64,
    peak_env: f64,
    peak_release_alpha: f64,
    tube_stage: TubeHarmonicStage,
    t4b: T4bPhotocellState,
    up_fir: HalfbandFirState,
    down_fir: HalfbandFirState,
    up_fir_2: HalfbandFirState,
    down_fir_2: HalfbandFirState,
}

impl ChannelDspState {
    fn new(sample_rate_hz: f64, revision: T4bCellRevision) -> Self {
        let mut s = Self {
            dc_blocker: DcBlocker::new(sample_rate_hz),
            sc_hpf: SidechainBiquad::identity(),
            r37_shelf: SidechainBiquad::identity(),
            rms_sq: 0.0,
            rms_alpha: one_pole_alpha_from_ms(12.0, sample_rate_hz),
            peak_env: 0.0,
            peak_release_alpha: one_pole_alpha_from_ms(8.0, sample_rate_hz),
            tube_stage: TubeHarmonicStage::new(sample_rate_hz),
            t4b: T4bPhotocellState::new(revision, sample_rate_hz),
            up_fir: HalfbandFirState::new(),
            down_fir: HalfbandFirState::new(),
            up_fir_2: HalfbandFirState::new(),
            down_fir_2: HalfbandFirState::new(),
        };
        s.sc_hpf.configure_highpass(60.0, 0.707, sample_rate_hz);
        s.r37_shelf
            .configure_high_shelf(2_200.0, 4.5, sample_rate_hz);
        s
    }

    fn update_rates(&mut self, sample_rate_hz: f64, params: &OpticalLa2aParams) {
        self.dc_blocker.set_sample_rate(sample_rate_hz);
        self.sc_hpf
            .configure_highpass(params.sc_hpf_hz as f64, 0.707, sample_rate_hz);
        let r37_gain_db = (params.r37_emphasis as f64) * 10.5;
        self.r37_shelf
            .configure_high_shelf(2_200.0, r37_gain_db, sample_rate_hz);
        self.rms_alpha = one_pole_alpha_from_ms(12.0, sample_rate_hz);
        self.peak_release_alpha = one_pole_alpha_from_ms(8.0, sample_rate_hz);
        self.tube_stage.set_sample_rate(sample_rate_hz);
        self.t4b.update_coefficients(
            params.cell_revision,
            sample_rate_hz,
            params.aging_amount,
            params.ambient_temp_c,
        );
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.sc_hpf.reset();
        self.r37_shelf.reset();
        self.rms_sq = 0.0;
        self.peak_env = 0.0;
        self.tube_stage.reset();
        self.t4b.reset();
        self.up_fir.reset();
        self.down_fir.reset();
        self.up_fir_2.reset();
        self.down_fir_2.reset();
    }

    #[inline]
    fn detect_sidechain(&mut self, sc_sample: f64, mode: SidechainDetectorMode) -> f64 {
        let hp = self.sc_hpf.process(sc_sample);
        let emphasized = self.r37_shelf.process(hp);
        let mag = abs_f64(emphasized);
        let sq = emphasized * emphasized;
        self.rms_sq = flush_denormal_f64(sq + self.rms_alpha * (self.rms_sq - sq));
        let rms = sqrt_f64(max_f64(self.rms_sq, 0.0));
        if mag > self.peak_env {
            self.peak_env = mag;
        } else {
            self.peak_env =
                flush_denormal_f64(mag + self.peak_release_alpha * (self.peak_env - mag));
        }
        match mode {
            SidechainDetectorMode::Peak => self.peak_env,
            SidechainDetectorMode::Rms => rms * 1.15,
            SidechainDetectorMode::HybridPeakRms => 0.45 * self.peak_env + 0.55 * (rms * 1.15),
        }
    }

    fn is_finite(&self) -> bool {
        self.sc_hpf.is_finite()
            && self.r37_shelf.is_finite()
            && is_finite_f64(self.rms_sq)
            && is_finite_f64(self.peak_env)
            && self.tube_stage.is_finite()
            && self.t4b.is_finite()
            && self.up_fir.is_finite()
            && self.down_fir.is_finite()
            && self.up_fir_2.is_finite()
            && self.down_fir_2.is_finite()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalMeterSnapshot {
    pub input_peak_db: f32,
    pub input_rms_db: f32,
    pub output_peak_db: f32,
    pub output_rms_db: f32,
    pub gain_reduction_db: f32,
    pub el_luminance: f32,
    pub cds_resistance_ratio: f32,
    pub memory_charge: f32,
    pub fast_release_weight: f32,
    pub slow_release_weight: f32,
    pub harmonic_thd_estimate: f32,
    pub limiter_active: bool,
}

impl Default for OpticalMeterSnapshot {
    fn default() -> Self {
        Self {
            input_peak_db: SILENCE_FLOOR_DB,
            input_rms_db: SILENCE_FLOOR_DB,
            output_peak_db: SILENCE_FLOOR_DB,
            output_rms_db: SILENCE_FLOOR_DB,
            gain_reduction_db: 0.0,
            el_luminance: 0.0,
            cds_resistance_ratio: 1.0,
            memory_charge: 0.0,
            fast_release_weight: 1.0,
            slow_release_weight: 0.0,
            harmonic_thd_estimate: 0.0,
            limiter_active: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MeterRingBuffer {
    entries: [OpticalMeterSnapshot; METER_RING_CAPACITY],
    write_pos: usize,
    count: usize,
    peak_gr_hold_db: f32,
}

impl Default for MeterRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl MeterRingBuffer {
    pub fn new() -> Self {
        Self {
            entries: [OpticalMeterSnapshot::default(); METER_RING_CAPACITY],
            write_pos: 0,
            count: 0,
            peak_gr_hold_db: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.entries = [OpticalMeterSnapshot::default(); METER_RING_CAPACITY];
        self.write_pos = 0;
        self.count = 0;
        self.peak_gr_hold_db = 0.0;
    }

    pub fn push(&mut self, snapshot: OpticalMeterSnapshot) {
        self.entries[self.write_pos] = snapshot;
        self.write_pos = (self.write_pos + 1) % METER_RING_CAPACITY;
        if self.count < METER_RING_CAPACITY {
            self.count += 1;
        }
        if snapshot.gain_reduction_db > self.peak_gr_hold_db {
            self.peak_gr_hold_db = snapshot.gain_reduction_db;
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn latest(&self) -> Option<OpticalMeterSnapshot> {
        if self.count == 0 {
            return None;
        }
        let idx = if self.write_pos == 0 {
            METER_RING_CAPACITY - 1
        } else {
            self.write_pos - 1
        };
        Some(self.entries[idx])
    }

    pub fn get_recent(&self, age: usize) -> Option<OpticalMeterSnapshot> {
        if age >= self.count {
            return None;
        }
        let idx = (self.write_pos + METER_RING_CAPACITY - 1 - age) % METER_RING_CAPACITY;
        Some(self.entries[idx])
    }

    pub fn peak_gr_hold_db(&self) -> f32 {
        self.peak_gr_hold_db
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_gr_hold_db = 0.0;
    }

    pub fn average_gain_reduction_db(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut i = 0;
        while i < self.count {
            let idx = (self.write_pos + METER_RING_CAPACITY - 1 - i) % METER_RING_CAPACITY;
            sum += self.entries[idx].gain_reduction_db;
            i += 1;
        }
        sum / (self.count as f32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransferCurvePoint {
    pub input_db: f32,
    pub output_db: f32,
    pub gain_reduction_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseProfilePoint {
    pub elapsed_ms: f32,
    pub gain_reduction_db: f32,
    pub memory_charge: f32,
    pub slow_weight: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalPreset {
    pub name_zh: &'static str,
    pub category_zh: &'static str,
    pub params: OpticalLa2aParams,
}

pub fn builtin_preset(index: usize) -> Result<OpticalPreset, OpticalLa2aError> {
    if index >= PRESET_COUNT {
        return Err(OpticalLa2aError::PresetOutOfRange);
    }
    let preset = match index {
        0 => OpticalPreset {
            name_zh: "人声平滑电平",
            category_zh: "人声",
            params: OpticalLa2aParams {
                peak_reduction: 42.0,
                gain_db: 10.5,
                r37_emphasis: 0.55,
                sc_hpf_hz: 80.0,
                mix: 1.0,
                output_trim_db: 0.0,
                tube_drive: 0.28,
                memory_amount: 0.78,
                aging_amount: 0.12,
                ambient_temp_c: 25.0,
                headroom_db: -18.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::LinkedMax,
                detector_mode: SidechainDetectorMode::HybridPeakRms,
                tube_voicing: TubeVoicingMode::Classic12Ax7,
                cell_revision: T4bCellRevision::Standard1965,
                oversampling: OversamplingFactor::X1,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        1 => OpticalPreset {
            name_zh: "贝斯紧致支撑",
            category_zh: "贝斯",
            params: OpticalLa2aParams {
                peak_reduction: 56.0,
                gain_db: 14.0,
                r37_emphasis: 0.20,
                sc_hpf_hz: 45.0,
                mix: 1.0,
                output_trim_db: -1.0,
                tube_drive: 0.42,
                memory_amount: 0.65,
                aging_amount: 0.18,
                ambient_temp_c: 26.0,
                headroom_db: -18.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::LinkedRms,
                detector_mode: SidechainDetectorMode::Rms,
                tube_voicing: TubeVoicingMode::Warm6Aq5,
                cell_revision: T4bCellRevision::Standard1965,
                oversampling: OversamplingFactor::X2,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        2 => OpticalPreset {
            name_zh: "广播限幅保护",
            category_zh: "广播",
            params: OpticalLa2aParams {
                peak_reduction: 68.0,
                gain_db: 15.0,
                r37_emphasis: 0.85,
                sc_hpf_hz: 110.0,
                mix: 1.0,
                output_trim_db: -1.5,
                tube_drive: 0.15,
                memory_amount: 0.45,
                aging_amount: 0.05,
                ambient_temp_c: 24.0,
                headroom_db: -16.0,
                mode: OpticalMode::Limit,
                stereo_link: StereoLinkMode::LinkedMax,
                detector_mode: SidechainDetectorMode::Peak,
                tube_voicing: TubeVoicingMode::ModernClean,
                cell_revision: T4bCellRevision::FastBroadcast,
                oversampling: OversamplingFactor::X2,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        3 => OpticalPreset {
            name_zh: "总线胶水粘合",
            category_zh: "总线",
            params: OpticalLa2aParams {
                peak_reduction: 24.0,
                gain_db: 4.0,
                r37_emphasis: 0.35,
                sc_hpf_hz: 90.0,
                mix: 0.85,
                output_trim_db: 0.0,
                tube_drive: 0.22,
                memory_amount: 0.80,
                aging_amount: 0.20,
                ambient_temp_c: 25.0,
                headroom_db: -18.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::LinkedRms,
                detector_mode: SidechainDetectorMode::HybridPeakRms,
                tube_voicing: TubeVoicingMode::Classic12Ax7,
                cell_revision: T4bCellRevision::SlowMastering,
                oversampling: OversamplingFactor::X2,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        4 => OpticalPreset {
            name_zh: "木吉他自然光泽",
            category_zh: "原声",
            params: OpticalLa2aParams {
                peak_reduction: 32.0,
                gain_db: 6.5,
                r37_emphasis: 0.62,
                sc_hpf_hz: 70.0,
                mix: 0.9,
                output_trim_db: 0.0,
                tube_drive: 0.30,
                memory_amount: 0.70,
                aging_amount: 0.22,
                ambient_temp_c: 25.0,
                headroom_db: -20.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::MidSide,
                detector_mode: SidechainDetectorMode::HybridPeakRms,
                tube_voicing: TubeVoicingMode::Classic12Ax7,
                cell_revision: T4bCellRevision::Standard1965,
                oversampling: OversamplingFactor::X1,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        5 => OpticalPreset {
            name_zh: "鼓房复古呼吸",
            category_zh: "鼓组",
            params: OpticalLa2aParams {
                peak_reduction: 76.0,
                gain_db: 18.0,
                r37_emphasis: 0.30,
                sc_hpf_hz: 120.0,
                mix: 0.55,
                output_trim_db: -2.0,
                tube_drive: 0.68,
                memory_amount: 0.92,
                aging_amount: 0.45,
                ambient_temp_c: 30.0,
                headroom_db: -18.0,
                mode: OpticalMode::Limit,
                stereo_link: StereoLinkMode::LinkedMax,
                detector_mode: SidechainDetectorMode::Peak,
                tube_voicing: TubeVoicingMode::VintageAged,
                cell_revision: T4bCellRevision::AgedDualStage,
                oversampling: OversamplingFactor::X2,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        6 => OpticalPreset {
            name_zh: "母带轻柔控峰",
            category_zh: "母带",
            params: OpticalLa2aParams {
                peak_reduction: 16.0,
                gain_db: 2.0,
                r37_emphasis: 0.25,
                sc_hpf_hz: 95.0,
                mix: 1.0,
                output_trim_db: 0.0,
                tube_drive: 0.12,
                memory_amount: 0.85,
                aging_amount: 0.10,
                ambient_temp_c: 23.0,
                headroom_db: -18.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::LinkedMax,
                detector_mode: SidechainDetectorMode::HybridPeakRms,
                tube_voicing: TubeVoicingMode::ModernClean,
                cell_revision: T4bCellRevision::SlowMastering,
                oversampling: OversamplingFactor::X4,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
        _ => OpticalPreset {
            name_zh: "旁白播客均衡",
            category_zh: "播客",
            params: OpticalLa2aParams {
                peak_reduction: 52.0,
                gain_db: 12.5,
                r37_emphasis: 0.72,
                sc_hpf_hz: 100.0,
                mix: 1.0,
                output_trim_db: -0.5,
                tube_drive: 0.18,
                memory_amount: 0.60,
                aging_amount: 0.08,
                ambient_temp_c: 25.0,
                headroom_db: -18.0,
                mode: OpticalMode::Compress,
                stereo_link: StereoLinkMode::LinkedMax,
                detector_mode: SidechainDetectorMode::HybridPeakRms,
                tube_voicing: TubeVoicingMode::Classic12Ax7,
                cell_revision: T4bCellRevision::FastBroadcast,
                oversampling: OversamplingFactor::X1,
                bypass: false,
                use_external_sidechain: false,
                safety_limiter: true,
                dc_block_enabled: true,
            },
        },
    };
    Ok(preset)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSlot {
    SlotA,
    SlotB,
}

#[derive(Clone, Copy, Debug)]
pub struct DiagnosticReport {
    pub sample_rate_valid: bool,
    pub params_valid: bool,
    pub channels_finite: bool,
    pub memory_in_bounds: bool,
    pub meter_samples_collected: usize,
    pub healthy: bool,
}

pub struct OpticalLa2aLeveler {
    sample_rate_hz: f64,
    params: OpticalLa2aParams,
    channels: [ChannelDspState; MAX_CHANNELS],
    sm_peak_reduction: ParamSmoother,
    sm_gain_lin: ParamSmoother,
    sm_trim_lin: ParamSmoother,
    sm_mix: ParamSmoother,
    sm_tube_drive: ParamSmoother,
    meters: MeterRingBuffer,
    last_meter: OpticalMeterSnapshot,
    slot_a: Option<OpticalLa2aParams>,
    slot_b: Option<OpticalLa2aParams>,
    active_slot: ActiveSlot,
    total_frames_processed: u64,
}

impl OpticalLa2aLeveler {
    pub fn new(sample_rate_hz: f64) -> Result<Self, OpticalLa2aError> {
        if !is_finite_f64(sample_rate_hz)
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OpticalLa2aError::InvalidSampleRate);
        }
        let params = OpticalLa2aParams::default();
        let ch0 = ChannelDspState::new(sample_rate_hz, params.cell_revision);
        let ch1 = ChannelDspState::new(sample_rate_hz, params.cell_revision);
        let mut leveler = Self {
            sample_rate_hz,
            params,
            channels: [ch0, ch1],
            sm_peak_reduction: ParamSmoother::new(
                params.peak_reduction as f64,
                15.0,
                sample_rate_hz,
            ),
            sm_gain_lin: ParamSmoother::new(
                db_to_lin_f64(params.gain_db as f64),
                15.0,
                sample_rate_hz,
            ),
            sm_trim_lin: ParamSmoother::new(
                db_to_lin_f64(params.output_trim_db as f64),
                12.0,
                sample_rate_hz,
            ),
            sm_mix: ParamSmoother::new(params.mix as f64, 12.0, sample_rate_hz),
            sm_tube_drive: ParamSmoother::new(params.tube_drive as f64, 20.0, sample_rate_hz),
            meters: MeterRingBuffer::new(),
            last_meter: OpticalMeterSnapshot::default(),
            slot_a: Some(params),
            slot_b: None,
            active_slot: ActiveSlot::SlotA,
            total_frames_processed: 0,
        };
        leveler.sync_channel_configs();
        Ok(leveler)
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), OpticalLa2aError> {
        if !is_finite_f64(sample_rate_hz)
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OpticalLa2aError::InvalidSampleRate);
        }
        self.sample_rate_hz = sample_rate_hz;
        self.sm_peak_reduction.set_sample_rate(15.0, sample_rate_hz);
        self.sm_gain_lin.set_sample_rate(15.0, sample_rate_hz);
        self.sm_trim_lin.set_sample_rate(12.0, sample_rate_hz);
        self.sm_mix.set_sample_rate(12.0, sample_rate_hz);
        self.sm_tube_drive.set_sample_rate(20.0, sample_rate_hz);
        self.sync_channel_configs();
        Ok(())
    }

    pub fn params(&self) -> &OpticalLa2aParams {
        &self.params
    }

    pub fn set_params(&mut self, params: OpticalLa2aParams) -> Result<(), OpticalLa2aError> {
        params.validate()?;
        self.params = params;
        self.push_smoother_targets();
        self.sync_channel_configs();
        Ok(())
    }

    pub fn set_parameter(&mut self, id: ParameterId, value: f32) -> Result<(), OpticalLa2aError> {
        self.params.set_scalar(id, value)?;
        self.push_smoother_targets();
        if matches!(
            id,
            ParameterId::R37Emphasis
                | ParameterId::ScHpfHz
                | ParameterId::AgingAmount
                | ParameterId::AmbientTempC
        ) {
            self.sync_channel_configs();
        }
        Ok(())
    }

    pub fn load_preset(&mut self, index: usize) -> Result<OpticalPreset, OpticalLa2aError> {
        let preset = builtin_preset(index)?;
        self.set_params(preset.params)?;
        Ok(preset)
    }

    pub fn save_snapshot(&mut self, slot: ActiveSlot) {
        match slot {
            ActiveSlot::SlotA => self.slot_a = Some(self.params),
            ActiveSlot::SlotB => self.slot_b = Some(self.params),
        }
    }

    pub fn recall_snapshot(&mut self, slot: ActiveSlot) -> Result<(), OpticalLa2aError> {
        let maybe_params = match slot {
            ActiveSlot::SlotA => self.slot_a,
            ActiveSlot::SlotB => self.slot_b,
        };
        let target = match maybe_params {
            Some(p) => p,
            None => return Err(OpticalLa2aError::SnapshotEmpty),
        };
        self.set_params(target)?;
        self.active_slot = slot;
        Ok(())
    }

    pub fn toggle_ab_slot(&mut self) -> Result<ActiveSlot, OpticalLa2aError> {
        let next = match self.active_slot {
            ActiveSlot::SlotA => ActiveSlot::SlotB,
            ActiveSlot::SlotB => ActiveSlot::SlotA,
        };
        self.recall_snapshot(next)?;
        Ok(next)
    }

    pub fn active_slot(&self) -> ActiveSlot {
        self.active_slot
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.sm_peak_reduction
            .snap(self.params.peak_reduction as f64);
        self.sm_gain_lin
            .snap(db_to_lin_f64(self.params.gain_db as f64));
        self.sm_trim_lin
            .snap(db_to_lin_f64(self.params.output_trim_db as f64));
        self.sm_mix.snap(self.params.mix as f64);
        self.sm_tube_drive.snap(self.params.tube_drive as f64);
        self.meters.clear();
        self.last_meter = OpticalMeterSnapshot::default();
        self.total_frames_processed = 0;
    }

    pub fn meters(&self) -> &MeterRingBuffer {
        &self.meters
    }

    pub fn last_meter(&self) -> OpticalMeterSnapshot {
        self.last_meter
    }

    pub fn total_frames_processed(&self) -> u64 {
        self.total_frames_processed
    }

    pub fn current_gain_reduction_db(&self) -> f32 {
        self.last_meter.gain_reduction_db
    }

    pub fn current_memory_charge(&self) -> f32 {
        self.last_meter.memory_charge
    }

    pub fn diagnose(&self) -> DiagnosticReport {
        let sample_rate_valid = is_finite_f64(self.sample_rate_hz)
            && self.sample_rate_hz >= MIN_SAMPLE_RATE_HZ
            && self.sample_rate_hz <= MAX_SAMPLE_RATE_HZ;
        let params_valid = self.params.validate().is_ok();
        let channels_finite = self.channels[0].is_finite() && self.channels[1].is_finite();
        let memory_in_bounds = self.channels[0].t4b.memory_charge >= 0.0
            && self.channels[0].t4b.memory_charge <= 1.0
            && self.channels[1].t4b.memory_charge >= 0.0
            && self.channels[1].t4b.memory_charge <= 1.0;
        DiagnosticReport {
            sample_rate_valid,
            params_valid,
            channels_finite,
            memory_in_bounds,
            meter_samples_collected: self.meters.len(),
            healthy: sample_rate_valid && params_valid && channels_finite && memory_in_bounds,
        }
    }

    fn push_smoother_targets(&mut self) {
        self.sm_peak_reduction
            .set_target(self.params.peak_reduction as f64);
        self.sm_gain_lin
            .set_target(db_to_lin_f64(self.params.gain_db as f64));
        self.sm_trim_lin
            .set_target(db_to_lin_f64(self.params.output_trim_db as f64));
        self.sm_mix.set_target(self.params.mix as f64);
        self.sm_tube_drive.set_target(self.params.tube_drive as f64);
    }

    fn sync_channel_configs(&mut self) {
        let os_rate = self.sample_rate_hz * (self.params.oversampling.multiplier() as f64);
        self.channels[0].update_rates(os_rate, &self.params);
        self.channels[1].update_rates(os_rate, &self.params);
    }

    #[inline]
    fn apply_safety_limit(sample: f64, enabled: bool) -> (f64, bool) {
        if !enabled {
            return (sample, false);
        }
        let ceiling = 0.991_f64;
        let abs_s = abs_f64(sample);
        if abs_s <= ceiling {
            return (sample, false);
        }
        let excess = abs_s - ceiling;
        let limited = ceiling + (1.0 - ceiling) * tanh_f64(excess / max_f64(1.0 - ceiling, 1.0e-4));
        let signed = if sample < 0.0 { -limited } else { limited };
        (clamp_f64(signed, -1.0, 1.0), true)
    }

    #[inline]
    fn process_core_mono_rate(&mut self, dry: f64, sc_in: f64) -> (f64, f64, bool) {
        let pr = self.sm_peak_reduction.next();
        let gain_lin = self.sm_gain_lin.next();
        let trim_lin = self.sm_trim_lin.next();
        let mix = self.sm_mix.next();
        let drive = self.sm_tube_drive.next();

        let x = if self.params.dc_block_enabled {
            self.channels[0].dc_blocker.process(dry)
        } else {
            dry
        };
        let sc_sig = self.channels[0].detect_sidechain(sc_in, self.params.detector_mode);
        let gr_db = self.channels[0].t4b.step_gr_db(
            sc_sig,
            pr,
            self.params.mode,
            self.params.memory_amount as f64,
            self.params.aging_amount as f64,
            self.params.headroom_db as f64,
        );
        let gr_lin = db_to_lin_f64(-gr_db);
        let leveled = x * gr_lin * gain_lin;
        let colored = self.channels[0]
            .tube_stage
            .process(leveled, drive, self.params.tube_voicing);
        let blended = dry * (1.0 - mix) + colored * mix;
        let trimmed = blended * trim_lin;
        let (out, limited) = Self::apply_safety_limit(trimmed, self.params.safety_limiter);
        (flush_denormal_f64(out), gr_db, limited)
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let safe_in = if is_finite_f32(input) {
            input as f64
        } else {
            0.0
        };
        if self.params.bypass {
            self.total_frames_processed = self.total_frames_processed.saturating_add(1);
            return safe_in as f32;
        }
        let mult = self.params.oversampling.multiplier();
        let (out, gr_db, limited) = if mult == 1 {
            self.process_core_mono_rate(safe_in, safe_in)
        } else {
            let mut acc_out = 0.0;
            let mut last_gr = 0.0;
            let mut any_lim = false;
            let mut i = 0;
            while i < mult {
                let injected = if i == 0 { safe_in * (mult as f64) } else { 0.0 };
                let up = self.channels[0].up_fir.process(injected);
                let (y, gr, lim) = self.process_core_mono_rate(up, up);
                let dn = self.channels[0].down_fir.process(y);
                acc_out = dn;
                last_gr = gr;
                any_lim = any_lim || lim;
                i += 1;
            }
            (acc_out, last_gr, any_lim)
        };
        let snap = OpticalMeterSnapshot {
            input_peak_db: lin_to_db_f32(abs_f32(safe_in as f32)),
            input_rms_db: lin_to_db_f32(abs_f32(safe_in as f32)),
            output_peak_db: lin_to_db_f32(abs_f32(out as f32)),
            output_rms_db: lin_to_db_f32(abs_f32(out as f32)),
            gain_reduction_db: gr_db as f32,
            el_luminance: self.channels[0].t4b.el_luminance as f32,
            cds_resistance_ratio: self.channels[0].t4b.last_cds_resistance_ratio as f32,
            memory_charge: self.channels[0].t4b.memory_charge as f32,
            fast_release_weight: self.channels[0].t4b.last_fast_weight as f32,
            slow_release_weight: self.channels[0].t4b.last_slow_weight as f32,
            harmonic_thd_estimate: self.channels[0].tube_stage.last_thd_estimate as f32,
            limiter_active: limited,
        };
        self.last_meter = snap;
        self.total_frames_processed = self.total_frames_processed.saturating_add(1);
        out as f32
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_sample_stereo_sc(left, right, left, right)
    }

    #[inline]
    pub fn process_sample_stereo_sc(
        &mut self,
        left: f32,
        right: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> (f32, f32) {
        let in_l = if is_finite_f32(left) {
            left as f64
        } else {
            0.0
        };
        let in_r = if is_finite_f32(right) {
            right as f64
        } else {
            0.0
        };
        let key_l = if self.params.use_external_sidechain && is_finite_f32(sc_left) {
            sc_left as f64
        } else {
            in_l
        };
        let key_r = if self.params.use_external_sidechain && is_finite_f32(sc_right) {
            sc_right as f64
        } else {
            in_r
        };
        if self.params.bypass {
            self.total_frames_processed = self.total_frames_processed.saturating_add(1);
            return (in_l as f32, in_r as f32);
        }

        let pr = self.sm_peak_reduction.next();
        let gain_lin = self.sm_gain_lin.next();
        let trim_lin = self.sm_trim_lin.next();
        let mix = self.sm_mix.next();
        let drive = self.sm_tube_drive.next();

        let (xl, xr) = if self.params.dc_block_enabled {
            (
                self.channels[0].dc_blocker.process(in_l),
                self.channels[1].dc_blocker.process(in_r),
            )
        } else {
            (in_l, in_r)
        };

        let (out_l, out_r, gr_db, lim) = match self.params.stereo_link {
            StereoLinkMode::LinkedMax | StereoLinkMode::LinkedRms => {
                let d_l = self.channels[0].detect_sidechain(key_l, self.params.detector_mode);
                let d_r = self.channels[1].detect_sidechain(key_r, self.params.detector_mode);
                let det = match self.params.stereo_link {
                    StereoLinkMode::LinkedMax => max_f64(d_l, d_r),
                    _ => sqrt_f64(0.5 * (d_l * d_l + d_r * d_r)),
                };
                let gr = self.channels[0].t4b.step_gr_db(
                    det,
                    pr,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                let gr_lin = db_to_lin_f64(-gr);
                let cl = self.channels[0].tube_stage.process(
                    xl * gr_lin * gain_lin,
                    drive,
                    self.params.tube_voicing,
                );
                let cr = self.channels[1].tube_stage.process(
                    xr * gr_lin * gain_lin,
                    drive,
                    self.params.tube_voicing,
                );
                let bl = (in_l * (1.0 - mix) + cl * mix) * trim_lin;
                let br = (in_r * (1.0 - mix) + cr * mix) * trim_lin;
                let (ol, lim_l) = Self::apply_safety_limit(bl, self.params.safety_limiter);
                let (or, lim_r) = Self::apply_safety_limit(br, self.params.safety_limiter);
                (ol, or, gr, lim_l || lim_r)
            }
            StereoLinkMode::DualMono => {
                let d_l = self.channels[0].detect_sidechain(key_l, self.params.detector_mode);
                let d_r = self.channels[1].detect_sidechain(key_r, self.params.detector_mode);
                let gr_l = self.channels[0].t4b.step_gr_db(
                    d_l,
                    pr,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                let gr_r = self.channels[1].t4b.step_gr_db(
                    d_r,
                    pr,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                let cl = self.channels[0].tube_stage.process(
                    xl * db_to_lin_f64(-gr_l) * gain_lin,
                    drive,
                    self.params.tube_voicing,
                );
                let cr = self.channels[1].tube_stage.process(
                    xr * db_to_lin_f64(-gr_r) * gain_lin,
                    drive,
                    self.params.tube_voicing,
                );
                let bl = (in_l * (1.0 - mix) + cl * mix) * trim_lin;
                let br = (in_r * (1.0 - mix) + cr * mix) * trim_lin;
                let (ol, lim_l) = Self::apply_safety_limit(bl, self.params.safety_limiter);
                let (or, lim_r) = Self::apply_safety_limit(br, self.params.safety_limiter);
                (ol, or, max_f64(gr_l, gr_r), lim_l || lim_r)
            }
            StereoLinkMode::MidSide => {
                let inv_sq2 = core::f64::consts::FRAC_1_SQRT_2;
                let mid = (xl + xr) * inv_sq2;
                let side = (xl - xr) * inv_sq2;
                let km = (key_l + key_r) * inv_sq2;
                let ks = (key_l - key_r) * inv_sq2;
                let dm = self.channels[0].detect_sidechain(km, self.params.detector_mode);
                let ds = self.channels[1].detect_sidechain(ks, self.params.detector_mode);
                let gr_m = self.channels[0].t4b.step_gr_db(
                    dm,
                    pr,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                let gr_s = self.channels[1].t4b.step_gr_db(
                    ds,
                    pr * 0.85,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                let cm = self.channels[0].tube_stage.process(
                    mid * db_to_lin_f64(-gr_m) * gain_lin,
                    drive,
                    self.params.tube_voicing,
                );
                let cs = self.channels[1].tube_stage.process(
                    side * db_to_lin_f64(-gr_s) * gain_lin,
                    drive * 0.7,
                    self.params.tube_voicing,
                );
                let dl = (cm + cs) * inv_sq2;
                let dr = (cm - cs) * inv_sq2;
                let bl = (in_l * (1.0 - mix) + dl * mix) * trim_lin;
                let br = (in_r * (1.0 - mix) + dr * mix) * trim_lin;
                let (ol, lim_l) = Self::apply_safety_limit(bl, self.params.safety_limiter);
                let (or, lim_r) = Self::apply_safety_limit(br, self.params.safety_limiter);
                (ol, or, max_f64(gr_m, gr_s), lim_l || lim_r)
            }
        };

        let in_peak = max_f64(abs_f64(in_l), abs_f64(in_r));
        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.last_meter = OpticalMeterSnapshot {
            input_peak_db: lin_to_db_f32(in_peak as f32),
            input_rms_db: lin_to_db_f32((sqrt_f64(0.5 * (in_l * in_l + in_r * in_r))) as f32),
            output_peak_db: lin_to_db_f32(out_peak as f32),
            output_rms_db: lin_to_db_f32((sqrt_f64(0.5 * (out_l * out_l + out_r * out_r))) as f32),
            gain_reduction_db: gr_db as f32,
            el_luminance: self.channels[0].t4b.el_luminance as f32,
            cds_resistance_ratio: self.channels[0].t4b.last_cds_resistance_ratio as f32,
            memory_charge: self.channels[0].t4b.memory_charge as f32,
            fast_release_weight: self.channels[0].t4b.last_fast_weight as f32,
            slow_release_weight: self.channels[0].t4b.last_slow_weight as f32,
            harmonic_thd_estimate: max_f32(
                self.channels[0].tube_stage.last_thd_estimate as f32,
                self.channels[1].tube_stage.last_thd_estimate as f32,
            ),
            limiter_active: lim,
        };
        self.total_frames_processed = self.total_frames_processed.saturating_add(1);
        (
            flush_denormal_f64(out_l) as f32,
            flush_denormal_f64(out_r) as f32,
        )
    }

    pub fn process_mono_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<OpticalMeterSnapshot, OpticalLa2aError> {
        if buffer.is_empty() {
            return Err(OpticalLa2aError::InvalidBlockSize);
        }
        if buffer.len() > MAX_BLOCK_SIZE {
            return Err(OpticalLa2aError::BufferTooLarge);
        }
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;
        let mut max_gr = 0.0_f32;
        let mut any_lim = false;
        let mut i = 0;
        while i < buffer.len() {
            let x = if is_finite_f32(buffer[i]) {
                buffer[i] as f64
            } else {
                0.0
            };
            in_peak = max_f64(in_peak, abs_f64(x));
            in_sq += x * x;
            let y = self.process_sample_mono(x as f32);
            let yf = y as f64;
            out_peak = max_f64(out_peak, abs_f64(yf));
            out_sq += yf * yf;
            if self.last_meter.gain_reduction_db > max_gr {
                max_gr = self.last_meter.gain_reduction_db;
            }
            any_lim = any_lim || self.last_meter.limiter_active;
            buffer[i] = y;
            i += 1;
        }
        let inv_n = 1.0 / (buffer.len() as f64);
        let snap = OpticalMeterSnapshot {
            input_peak_db: lin_to_db_f32(in_peak as f32),
            input_rms_db: lin_to_db_f32(sqrt_f64(in_sq * inv_n) as f32),
            output_peak_db: lin_to_db_f32(out_peak as f32),
            output_rms_db: lin_to_db_f32(sqrt_f64(out_sq * inv_n) as f32),
            gain_reduction_db: max_gr,
            el_luminance: self.channels[0].t4b.el_luminance as f32,
            cds_resistance_ratio: self.channels[0].t4b.last_cds_resistance_ratio as f32,
            memory_charge: self.channels[0].t4b.memory_charge as f32,
            fast_release_weight: self.channels[0].t4b.last_fast_weight as f32,
            slow_release_weight: self.channels[0].t4b.last_slow_weight as f32,
            harmonic_thd_estimate: self.channels[0].tube_stage.last_thd_estimate as f32,
            limiter_active: any_lim,
        };
        self.last_meter = snap;
        self.meters.push(snap);
        Ok(snap)
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<OpticalMeterSnapshot, OpticalLa2aError> {
        if input.len() != output.len() {
            return Err(OpticalLa2aError::BufferMismatch);
        }
        output.copy_from_slice(input);
        self.process_mono_in_place(output)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<OpticalMeterSnapshot, OpticalLa2aError> {
        if left.len() != right.len() {
            return Err(OpticalLa2aError::BufferMismatch);
        }
        if left.is_empty() {
            return Err(OpticalLa2aError::InvalidBlockSize);
        }
        if left.len() > MAX_BLOCK_SIZE {
            return Err(OpticalLa2aError::BufferTooLarge);
        }
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;
        let mut max_gr = 0.0_f32;
        let mut any_lim = false;
        let mut i = 0;
        while i < left.len() {
            let xl = if is_finite_f32(left[i]) {
                left[i] as f64
            } else {
                0.0
            };
            let xr = if is_finite_f32(right[i]) {
                right[i] as f64
            } else {
                0.0
            };
            in_peak = max_f64(in_peak, max_f64(abs_f64(xl), abs_f64(xr)));
            in_sq += 0.5 * (xl * xl + xr * xr);
            let (yl, yr) = self.process_sample_stereo(xl as f32, xr as f32);
            let ylf = yl as f64;
            let yrf = yr as f64;
            out_peak = max_f64(out_peak, max_f64(abs_f64(ylf), abs_f64(yrf)));
            out_sq += 0.5 * (ylf * ylf + yrf * yrf);
            if self.last_meter.gain_reduction_db > max_gr {
                max_gr = self.last_meter.gain_reduction_db;
            }
            any_lim = any_lim || self.last_meter.limiter_active;
            left[i] = yl;
            right[i] = yr;
            i += 1;
        }
        let inv_n = 1.0 / (left.len() as f64);
        let snap = OpticalMeterSnapshot {
            input_peak_db: lin_to_db_f32(in_peak as f32),
            input_rms_db: lin_to_db_f32(sqrt_f64(in_sq * inv_n) as f32),
            output_peak_db: lin_to_db_f32(out_peak as f32),
            output_rms_db: lin_to_db_f32(sqrt_f64(out_sq * inv_n) as f32),
            gain_reduction_db: max_gr,
            el_luminance: self.channels[0].t4b.el_luminance as f32,
            cds_resistance_ratio: self.channels[0].t4b.last_cds_resistance_ratio as f32,
            memory_charge: self.channels[0].t4b.memory_charge as f32,
            fast_release_weight: self.channels[0].t4b.last_fast_weight as f32,
            slow_release_weight: self.channels[0].t4b.last_slow_weight as f32,
            harmonic_thd_estimate: max_f32(
                self.channels[0].tube_stage.last_thd_estimate as f32,
                self.channels[1].tube_stage.last_thd_estimate as f32,
            ),
            limiter_active: any_lim,
        };
        self.last_meter = snap;
        self.meters.push(snap);
        Ok(snap)
    }

    pub fn process_stereo_with_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<OpticalMeterSnapshot, OpticalLa2aError> {
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(OpticalLa2aError::BufferMismatch);
        }
        if left.is_empty() {
            return Err(OpticalLa2aError::InvalidBlockSize);
        }
        if left.len() > MAX_BLOCK_SIZE {
            return Err(OpticalLa2aError::BufferTooLarge);
        }
        let mut max_gr = 0.0_f32;
        let mut in_peak = 0.0_f64;
        let mut out_peak = 0.0_f64;
        let mut any_lim = false;
        let prev_sc = self.params.use_external_sidechain;
        self.params.use_external_sidechain = true;
        let mut i = 0;
        while i < left.len() {
            in_peak = max_f64(
                in_peak,
                max_f64(abs_f64(left[i] as f64), abs_f64(right[i] as f64)),
            );
            let (yl, yr) =
                self.process_sample_stereo_sc(left[i], right[i], sc_left[i], sc_right[i]);
            out_peak = max_f64(out_peak, max_f64(abs_f64(yl as f64), abs_f64(yr as f64)));
            if self.last_meter.gain_reduction_db > max_gr {
                max_gr = self.last_meter.gain_reduction_db;
            }
            any_lim = any_lim || self.last_meter.limiter_active;
            left[i] = yl;
            right[i] = yr;
            i += 1;
        }
        self.params.use_external_sidechain = prev_sc;
        let snap = OpticalMeterSnapshot {
            input_peak_db: lin_to_db_f32(in_peak as f32),
            input_rms_db: self.last_meter.input_rms_db,
            output_peak_db: lin_to_db_f32(out_peak as f32),
            output_rms_db: self.last_meter.output_rms_db,
            gain_reduction_db: max_gr,
            el_luminance: self.channels[0].t4b.el_luminance as f32,
            cds_resistance_ratio: self.channels[0].t4b.last_cds_resistance_ratio as f32,
            memory_charge: self.channels[0].t4b.memory_charge as f32,
            fast_release_weight: self.channels[0].t4b.last_fast_weight as f32,
            slow_release_weight: self.channels[0].t4b.last_slow_weight as f32,
            harmonic_thd_estimate: max_f32(
                self.channels[0].tube_stage.last_thd_estimate as f32,
                self.channels[1].tube_stage.last_thd_estimate as f32,
            ),
            limiter_active: any_lim,
        };
        self.last_meter = snap;
        self.meters.push(snap);
        Ok(snap)
    }

    pub fn compute_transfer_curve(&self) -> [TransferCurvePoint; TRANSFER_CURVE_POINTS] {
        let mut points = [TransferCurvePoint {
            input_db: 0.0,
            output_db: 0.0,
            gain_reduction_db: 0.0,
        }; TRANSFER_CURVE_POINTS];
        let mut idx = 0;
        while idx < TRANSFER_CURVE_POINTS {
            let in_db = -60.0 + (idx as f32) * 2.0;
            let in_lin = db_to_lin_f64(in_db as f64);
            let mut probe = T4bPhotocellState::new(self.params.cell_revision, self.sample_rate_hz);
            probe.update_coefficients(
                self.params.cell_revision,
                self.sample_rate_hz,
                self.params.aging_amount,
                self.params.ambient_temp_c,
            );
            let mut gr = 0.0;
            let mut step = 0;
            while step < 240 {
                gr = probe.step_gr_db(
                    in_lin,
                    self.params.peak_reduction as f64,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                step += 1;
            }
            let out_db = in_db - (gr as f32) + self.params.gain_db + self.params.output_trim_db;
            points[idx] = TransferCurvePoint {
                input_db: in_db,
                output_db: out_db,
                gain_reduction_db: gr as f32,
            };
            idx += 1;
        }
        points
    }

    pub fn compute_release_profile(
        &self,
        charge_duration_ms: f32,
        total_release_ms: f32,
    ) -> Result<[ReleaseProfilePoint; RELEASE_PROFILE_POINTS], OpticalLa2aError> {
        if !is_finite_f32(charge_duration_ms)
            || !is_finite_f32(total_release_ms)
            || charge_duration_ms < 5.0
            || charge_duration_ms > 10_000.0
            || total_release_ms < 20.0
            || total_release_ms > 20_000.0
        {
            return Err(OpticalLa2aError::InvalidParameter);
        }
        let sim_sr = 1_000.0;
        let mut probe = T4bPhotocellState::new(self.params.cell_revision, sim_sr);
        probe.update_coefficients(
            self.params.cell_revision,
            sim_sr,
            self.params.aging_amount,
            self.params.ambient_temp_c,
        );
        let charge_steps = charge_duration_ms as usize;
        let mut c = 0;
        while c < charge_steps {
            let _ = probe.step_gr_db(
                0.75,
                max_f32(self.params.peak_reduction, 55.0) as f64,
                self.params.mode,
                self.params.memory_amount as f64,
                self.params.aging_amount as f64,
                self.params.headroom_db as f64,
            );
            c += 1;
        }

        let mut profile = [ReleaseProfilePoint {
            elapsed_ms: 0.0,
            gain_reduction_db: 0.0,
            memory_charge: 0.0,
            slow_weight: 0.0,
        }; RELEASE_PROFILE_POINTS];
        let step_ms = total_release_ms / (RELEASE_PROFILE_POINTS as f32);
        let mut p = 0;
        while p < RELEASE_PROFILE_POINTS {
            let target_ms = (p as f32) * step_ms;
            let sub_steps = if p == 0 {
                0
            } else {
                max_f32(step_ms, 1.0) as usize
            };
            let mut s = 0;
            while s < sub_steps {
                let _ = probe.step_gr_db(
                    0.0,
                    max_f32(self.params.peak_reduction, 55.0) as f64,
                    self.params.mode,
                    self.params.memory_amount as f64,
                    self.params.aging_amount as f64,
                    self.params.headroom_db as f64,
                );
                s += 1;
            }
            profile[p] = ReleaseProfilePoint {
                elapsed_ms: target_ms,
                gain_reduction_db: probe.last_gr_db as f32,
                memory_charge: probe.memory_charge as f32,
                slow_weight: probe.last_slow_weight as f32,
            };
            p += 1;
        }
        Ok(profile)
    }
}

#[cfg(test)]
mod tests;
