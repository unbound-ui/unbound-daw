#![cfg_attr(not(test), no_std)]

use core::fmt;

const MATH_PI_F64: f64 = core::f64::consts::PI;
const MATH_TAU_F64: f64 = core::f64::consts::TAU;
const MATH_LN2_F64: f64 = core::f64::consts::LN_2;
const MATH_LN10_F64: f64 = core::f64::consts::LN_10;
const MATH_LOG2E_F64: f64 = core::f64::consts::LOG2_E;
const MATH_INV_LN10_F64: f64 = 0.434_294_481_903_251_8;
const MATH_FLOOR_DB: f64 = -120.0;
const MATH_EPS_F64: f64 = 1.0e-12;
const MATH_MIN_SR_HZ: f64 = 8_000.0;
const MATH_MAX_SR_HZ: f64 = 384_000.0;
const PRESET_BANK_CAPACITY: usize = 8;
const MAX_STABLE_BLOCK: usize = 16_384;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[cfg(test)]
#[inline]
fn abs_f32(x: f32) -> f32 {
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
fn sanitize_f64(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn sanitize_f64_counted(x: f64, non_finite_hits: &mut u64) -> f64 {
    if x.is_finite() {
        x
    } else {
        *non_finite_hits = non_finite_hits.saturating_add(1);
        0.0
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let xi = x as i64;
    let xf = xi as f64;
    if xf > x { xf - 1.0 } else { xf }
}

#[inline]
fn wrap_angle_rad(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let turns = floor_f64((angle + MATH_PI_F64) / MATH_TAU_F64);
    angle - turns * MATH_TAU_F64
}

#[inline]
fn sin_approx_f64(angle: f64) -> f64 {
    let mut x = wrap_angle_rad(angle);
    if x > MATH_PI_F64 * 0.5 {
        x = MATH_PI_F64 - x;
    } else if x < -MATH_PI_F64 * 0.5 {
        x = -MATH_PI_F64 - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let raw = x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0;
    clamp_f64(raw, -1.0, 1.0)
}

#[inline]
fn cos_approx_f64(angle: f64) -> f64 {
    sin_approx_f64(angle + MATH_PI_F64 * 0.5)
}

#[cfg(test)]
#[inline]
fn tan_approx_f64(angle: f64) -> f64 {
    let s = sin_approx_f64(angle);
    let c = cos_approx_f64(angle);
    let denom = if abs_f64(c) < 1.0e-7 {
        if c < 0.0 { -1.0e-7 } else { 1.0e-7 }
    } else {
        c
    };
    s / denom
}

#[inline]
fn tanh_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 4.97 {
        return 1.0;
    }
    if x < -4.97 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    if abs_f64(den) < MATH_EPS_F64 {
        0.0
    } else {
        clamp_f64(num / den, -1.0, 1.0)
    }
}

#[inline]
fn sqrt_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = if x > 1.0 { x * 0.5 } else { 1.0 };
    let bits = x.to_bits();
    let guess_bits = (bits >> 1).saturating_add(0x1ff8_0000_0000_0000);
    let guess = f64::from_bits(guess_bits);
    if guess.is_finite() && guess > 0.0 {
        y = guess;
    }
    let mut idx = 0usize;
    while idx < 6 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

#[inline]
fn exp_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let xc = clamp_f64(x, -80.0, 80.0);
    let scaled = xc * MATH_LOG2E_F64;
    let k = floor_f64(scaled + 0.5);
    let r = xc - k * MATH_LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let p = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let ki = k as i32;
    let exp_bits = ((ki + 1023).clamp(1, 2046) as u64) << 52;
    p * f64::from_bits(exp_bits)
}

#[inline]
fn ln_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let mut e = raw_exp - 1023;
    if raw_exp == 0 {
        let mut norm = x;
        while norm < 1.0 && e > -1074 {
            norm *= 2.0;
            e -= 1;
        }
        m = norm;
    }
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    let t11 = t9 * t2;
    let poly = 2.0 * (t + t3 / 3.0 + t5 / 5.0 + t7 / 7.0 + t9 / 9.0 + t11 / 11.0);
    (e as f64) * MATH_LN2_F64 + poly
}

#[inline]
fn log10_approx_f64(x: f64) -> f64 {
    ln_approx_f64(x) * MATH_INV_LN10_F64
}

#[inline]
fn pow10_approx_f64(x: f64) -> f64 {
    exp_approx_f64(x * MATH_LN10_F64)
}

#[inline]
fn pow_positive_f64(base: f64, exp: f64) -> f64 {
    if !base.is_finite() || !exp.is_finite() || base <= 0.0 {
        return 0.0;
    }
    exp_approx_f64(exp * ln_approx_f64(base))
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MATH_FLOOR_DB {
        return 0.0;
    }
    pow10_approx_f64(clamp_f64(db, MATH_FLOOR_DB, 48.0) * 0.05)
}

#[inline]
fn linear_to_db(amp: f64) -> f64 {
    let a = abs_f64(sanitize_f64(amp));
    if a <= 1.0e-6 {
        MATH_FLOOR_DB
    } else {
        clamp_f64(20.0 * log10_approx_f64(a), MATH_FLOOR_DB, 48.0)
    }
}

#[inline]
fn fnv_update_u64(hash: &mut u64, val: u64) {
    let bytes = val.to_le_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        *hash ^= bytes[idx] as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
        idx += 1;
    }
}

#[inline]
fn fnv_update_f64(hash: &mut u64, val: f64) {
    let clean = if val == 0.0 || !val.is_finite() {
        0.0
    } else {
        val
    };
    fnv_update_u64(hash, clean.to_bits());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubharmonicError {
    InvalidSampleRate,
    InvalidDetectBand,
    InvalidCrossoverFrequency,
    InvalidSubPostFilter,
    InvalidOutputHighPass,
    InvalidDryLowCut,
    InvalidDcBlockFrequency,
    InvalidLevelParameter,
    InvalidWetDryMix,
    InvalidDutyCycle,
    InvalidHysteresisRange,
    InvalidPeriodBounds,
    InvalidPitchLockInertia,
    InvalidEnvelopeTiming,
    InvalidEnvelopeSensitivity,
    InvalidEnvelopeExponent,
    InvalidGateThreshold,
    InvalidDuckDepth,
    InvalidDriveDb,
    InvalidBiasOffset,
    InvalidSmoothMs,
    InvalidOutputGainDb,
    InvalidCeilingDb,
    InvalidStereoWidth,
    InvalidPhaseOffset,
    BufferLengthMismatch,
    BlockSizeExceeded,
    PresetIndexOutOfRange,
    PresetSlotEmpty,
    InvalidNonFiniteParameter,
}

impl SubharmonicError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDetectBand => "检测带通滤波器频率无效，要求低切小于高切且低于奈奎斯特频率",
            Self::InvalidCrossoverFrequency => {
                "次谐波分频点频率无效，必须位于 20 Hz 至 600 Hz 且低于奈奎斯特频率"
            }
            Self::InvalidSubPostFilter => {
                "次谐波后置低通滤波器频率无效，必须位于 30 Hz 至 800 Hz 之间"
            }
            Self::InvalidOutputHighPass => {
                "输出高通保护滤波器频率无效，必须位于 5 Hz 至 120 Hz 之间"
            }
            Self::InvalidDryLowCut => "干声低切频率无效，必须位于 0 Hz 至 500 Hz 之间",
            Self::InvalidDcBlockFrequency => "直流阻塞滤波器频率无效，必须位于 2 Hz 至 40 Hz 之间",
            Self::InvalidLevelParameter => "分频层或直达层电平参数越界，必须在 0.0 至 2.0 之间",
            Self::InvalidWetDryMix => "干湿混合比例参数越界，必须在 0.0 至 1.0 之间",
            Self::InvalidDutyCycle => "次谐波脉冲占空比越界，必须在 0.1 至 0.9 之间",
            Self::InvalidHysteresisRange => {
                "施密特触发滞回阈值无效，要求上升阈值大于等于下降阈值且非负"
            }
            Self::InvalidPeriodBounds => "周期检测上下限无效，要求最小周期至少为 4 且小于最大周期",
            Self::InvalidPitchLockInertia => "音高锁定惯性系数越界，必须在 0.0 至 0.995 之间",
            Self::InvalidEnvelopeTiming => "包络追踪启动、保持或释放时间参数无效",
            Self::InvalidEnvelopeSensitivity => "包络追踪灵敏度越界，必须在 0.0 至 4.0 之间",
            Self::InvalidEnvelopeExponent => "包络响应曲线指数越界，必须在 0.25 至 4.0 之间",
            Self::InvalidGateThreshold => "包络噪声门阈值越界，必须在 -120 dB 至 0 dB 之间",
            Self::InvalidDuckDepth => "包络闪避深度越界，必须在 0.0 至 1.0 之间",
            Self::InvalidDriveDb => "次谐波饱和激励增益越界，必须在 -12 dB 至 36 dB 之间",
            Self::InvalidBiasOffset => "饱和非对称偏置越界，必须在 -0.5 至 0.5 之间",
            Self::InvalidSmoothMs => "参数平滑时间常数越界，必须在 0.1 ms 至 500 ms 之间",
            Self::InvalidOutputGainDb => "输出总增益越界，必须在 -48 dB 至 24 dB 之间",
            Self::InvalidCeilingDb => "输出限幅天花板越界，必须在 -24 dB 至 0 dB 之间",
            Self::InvalidStereoWidth => "立体声低频单声道收束系数越界，必须在 0.0 至 1.0 之间",
            Self::InvalidPhaseOffset => "相位偏移参数不是有限实数",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::BlockSizeExceeded => "单次处理块长度超出实时安全上限",
            Self::PresetIndexOutOfRange => "预设槽位索引越界，仅支持 0 至 7",
            Self::PresetSlotEmpty => "目标预设槽位为空，无法加载",
            Self::InvalidNonFiniteParameter => "配置参数包含 NaN 或无穷大非有限数值",
        }
    }
}

impl fmt::Display for SubharmonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubharmonicTopology {
    ClassicFlipFlop,
    ZeroCrossPhaseLock,
    DualBandSynth,
    AnalogSquareBlend,
    HybridSubHarmonic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubWaveShape {
    PureSine,
    WarmTriangle,
    SoftClippedSquare,
    OddHarmonicSaw,
    FilteredPulse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingMode {
    PeakFast,
    RmsSmooth,
    DualEnvelope,
    AdaptiveTransient,
    HybridFollow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverSlope {
    SecondOrder12dB,
    FourthOrder24dB,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    DualMono,
    LinkedPeak,
    MidSideSubMono,
    SidePreservedDry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaturationCurve {
    SoftTanh,
    WarmTube,
    TapeAsymmetric,
    FoldbackMild,
    HardClamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimiterMode {
    Off,
    SoftCeiling,
    LookaheadFreePeak,
    TrueClipGuard,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubharmonicConfig {
    pub sample_rate_hz: f64,
    pub topology: SubharmonicTopology,
    pub wave_shape: SubWaveShape,
    pub tracking_mode: TrackingMode,
    pub crossover_slope: CrossoverSlope,
    pub stereo_link: StereoLinkMode,
    pub saturation: SaturationCurve,
    pub limiter_mode: LimiterMode,
    pub detect_hpf_hz: f64,
    pub detect_lpf_hz: f64,
    pub sub_crossover_hz: f64,
    pub sub_post_lpf_hz: f64,
    pub output_hpf_hz: f64,
    pub dry_low_cut_hz: f64,
    pub dc_block_hz: f64,
    pub oct1_level: f64,
    pub oct2_level: f64,
    pub fifth_sub_level: f64,
    pub direct_level: f64,
    pub wet_mix: f64,
    pub dry_mix: f64,
    pub phase_offset_oct1_rad: f64,
    pub phase_offset_oct2_rad: f64,
    pub oct1_duty_cycle: f64,
    pub oct2_duty_cycle: f64,
    pub invert_sub_polarity: bool,
    pub hysteresis_up: f64,
    pub hysteresis_down: f64,
    pub min_period_samples: usize,
    pub max_period_samples: usize,
    pub pitch_lock_inertia: f64,
    pub env_attack_ms: f64,
    pub env_release_ms: f64,
    pub env_hold_ms: f64,
    pub env_sensitivity: f64,
    pub env_gate_threshold_db: f64,
    pub env_duck_depth: f64,
    pub env_curve_exponent: f64,
    pub drive_db: f64,
    pub bias_offset: f64,
    pub param_smooth_ms: f64,
    pub output_gain_db: f64,
    pub ceiling_db: f64,
    pub stereo_sub_mono_width: f64,
}

impl Default for SubharmonicConfig {
    fn default() -> Self {
        Self::default_bass_enhancer(48_000.0)
    }
}

impl SubharmonicConfig {
    pub fn default_bass_enhancer(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            topology: SubharmonicTopology::HybridSubHarmonic,
            wave_shape: SubWaveShape::PureSine,
            tracking_mode: TrackingMode::DualEnvelope,
            crossover_slope: CrossoverSlope::FourthOrder24dB,
            stereo_link: StereoLinkMode::MidSideSubMono,
            saturation: SaturationCurve::WarmTube,
            limiter_mode: LimiterMode::SoftCeiling,
            detect_hpf_hz: 45.0,
            detect_lpf_hz: 240.0,
            sub_crossover_hz: 120.0,
            sub_post_lpf_hz: 140.0,
            output_hpf_hz: 22.0,
            dry_low_cut_hz: 0.0,
            dc_block_hz: 12.0,
            oct1_level: 0.72,
            oct2_level: 0.18,
            fifth_sub_level: 0.08,
            direct_level: 1.0,
            wet_mix: 0.42,
            dry_mix: 0.88,
            phase_offset_oct1_rad: 0.0,
            phase_offset_oct2_rad: 0.0,
            oct1_duty_cycle: 0.5,
            oct2_duty_cycle: 0.5,
            invert_sub_polarity: false,
            hysteresis_up: 0.015,
            hysteresis_down: 0.005,
            min_period_samples: 40,
            max_period_samples: 4_800,
            pitch_lock_inertia: 0.72,
            env_attack_ms: 4.5,
            env_release_ms: 110.0,
            env_hold_ms: 12.0,
            env_sensitivity: 1.25,
            env_gate_threshold_db: -54.0,
            env_duck_depth: 0.15,
            env_curve_exponent: 1.1,
            drive_db: 3.5,
            bias_offset: 0.02,
            param_smooth_ms: 12.0,
            output_gain_db: 0.0,
            ceiling_db: -0.5,
            stereo_sub_mono_width: 0.0,
        }
    }

    pub fn default_synth_octaver(sample_rate_hz: f64) -> Self {
        let mut cfg = Self::default_bass_enhancer(sample_rate_hz);
        cfg.topology = SubharmonicTopology::AnalogSquareBlend;
        cfg.wave_shape = SubWaveShape::SoftClippedSquare;
        cfg.tracking_mode = TrackingMode::PeakFast;
        cfg.saturation = SaturationCurve::TapeAsymmetric;
        cfg.detect_hpf_hz = 65.0;
        cfg.detect_lpf_hz = 420.0;
        cfg.sub_crossover_hz = 160.0;
        cfg.sub_post_lpf_hz = 280.0;
        cfg.oct1_level = 0.95;
        cfg.oct2_level = 0.45;
        cfg.fifth_sub_level = 0.2;
        cfg.wet_mix = 0.68;
        cfg.dry_mix = 0.62;
        cfg.oct1_duty_cycle = 0.42;
        cfg.oct2_duty_cycle = 0.56;
        cfg.drive_db = 8.0;
        cfg.bias_offset = 0.06;
        cfg.env_attack_ms = 2.0;
        cfg.env_release_ms = 85.0;
        cfg
    }

    pub fn default_kick_sub_anchor(sample_rate_hz: f64) -> Self {
        let mut cfg = Self::default_bass_enhancer(sample_rate_hz);
        cfg.topology = SubharmonicTopology::ClassicFlipFlop;
        cfg.wave_shape = SubWaveShape::WarmTriangle;
        cfg.tracking_mode = TrackingMode::AdaptiveTransient;
        cfg.detect_hpf_hz = 40.0;
        cfg.detect_lpf_hz = 140.0;
        cfg.sub_crossover_hz = 90.0;
        cfg.sub_post_lpf_hz = 95.0;
        cfg.output_hpf_hz = 26.0;
        cfg.oct1_level = 0.85;
        cfg.oct2_level = 0.0;
        cfg.fifth_sub_level = 0.0;
        cfg.wet_mix = 0.35;
        cfg.dry_mix = 1.0;
        cfg.env_attack_ms = 1.2;
        cfg.env_hold_ms = 25.0;
        cfg.env_release_ms = 145.0;
        cfg.env_gate_threshold_db = -42.0;
        cfg.env_duck_depth = 0.28;
        cfg.drive_db = 2.0;
        cfg
    }

    pub fn default_mono_maker_sub(sample_rate_hz: f64) -> Self {
        let mut cfg = Self::default_bass_enhancer(sample_rate_hz);
        cfg.topology = SubharmonicTopology::ZeroCrossPhaseLock;
        cfg.wave_shape = SubWaveShape::PureSine;
        cfg.tracking_mode = TrackingMode::RmsSmooth;
        cfg.stereo_link = StereoLinkMode::SidePreservedDry;
        cfg.dry_low_cut_hz = 85.0;
        cfg.sub_crossover_hz = 110.0;
        cfg.sub_post_lpf_hz = 115.0;
        cfg.oct1_level = 0.62;
        cfg.oct2_level = 0.1;
        cfg.fifth_sub_level = 0.0;
        cfg.wet_mix = 0.38;
        cfg.dry_mix = 0.92;
        cfg.stereo_sub_mono_width = 0.0;
        cfg.limiter_mode = LimiterMode::TrueClipGuard;
        cfg
    }

    pub fn validate(&self) -> Result<(), SubharmonicError> {
        let fields = [
            self.sample_rate_hz,
            self.detect_hpf_hz,
            self.detect_lpf_hz,
            self.sub_crossover_hz,
            self.sub_post_lpf_hz,
            self.output_hpf_hz,
            self.dry_low_cut_hz,
            self.dc_block_hz,
            self.oct1_level,
            self.oct2_level,
            self.fifth_sub_level,
            self.direct_level,
            self.wet_mix,
            self.dry_mix,
            self.phase_offset_oct1_rad,
            self.phase_offset_oct2_rad,
            self.oct1_duty_cycle,
            self.oct2_duty_cycle,
            self.hysteresis_up,
            self.hysteresis_down,
            self.pitch_lock_inertia,
            self.env_attack_ms,
            self.env_release_ms,
            self.env_hold_ms,
            self.env_sensitivity,
            self.env_gate_threshold_db,
            self.env_duck_depth,
            self.env_curve_exponent,
            self.drive_db,
            self.bias_offset,
            self.param_smooth_ms,
            self.output_gain_db,
            self.ceiling_db,
            self.stereo_sub_mono_width,
        ];
        let mut idx = 0usize;
        while idx < fields.len() {
            if !fields[idx].is_finite() {
                return Err(SubharmonicError::InvalidNonFiniteParameter);
            }
            idx += 1;
        }
        if self.sample_rate_hz < MATH_MIN_SR_HZ || self.sample_rate_hz > MATH_MAX_SR_HZ {
            return Err(SubharmonicError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.48;
        if self.detect_hpf_hz < 10.0
            || self.detect_lpf_hz > nyquist
            || self.detect_hpf_hz >= self.detect_lpf_hz
        {
            return Err(SubharmonicError::InvalidDetectBand);
        }
        if self.sub_crossover_hz < 20.0
            || self.sub_crossover_hz > 600.0
            || self.sub_crossover_hz >= nyquist
        {
            return Err(SubharmonicError::InvalidCrossoverFrequency);
        }
        if self.sub_post_lpf_hz < 30.0
            || self.sub_post_lpf_hz > 800.0
            || self.sub_post_lpf_hz >= nyquist
        {
            return Err(SubharmonicError::InvalidSubPostFilter);
        }
        if self.output_hpf_hz < 5.0 || self.output_hpf_hz > 120.0 || self.output_hpf_hz >= nyquist {
            return Err(SubharmonicError::InvalidOutputHighPass);
        }
        if self.dry_low_cut_hz < 0.0
            || self.dry_low_cut_hz > 500.0
            || self.dry_low_cut_hz >= nyquist
        {
            return Err(SubharmonicError::InvalidDryLowCut);
        }
        if self.dc_block_hz < 2.0 || self.dc_block_hz > 40.0 {
            return Err(SubharmonicError::InvalidDcBlockFrequency);
        }
        if self.oct1_level < 0.0
            || self.oct1_level > 2.0
            || self.oct2_level < 0.0
            || self.oct2_level > 2.0
            || self.fifth_sub_level < 0.0
            || self.fifth_sub_level > 2.0
            || self.direct_level < 0.0
            || self.direct_level > 2.0
        {
            return Err(SubharmonicError::InvalidLevelParameter);
        }
        if self.wet_mix < 0.0 || self.wet_mix > 1.0 || self.dry_mix < 0.0 || self.dry_mix > 1.0 {
            return Err(SubharmonicError::InvalidWetDryMix);
        }
        if self.oct1_duty_cycle < 0.1
            || self.oct1_duty_cycle > 0.9
            || self.oct2_duty_cycle < 0.1
            || self.oct2_duty_cycle > 0.9
        {
            return Err(SubharmonicError::InvalidDutyCycle);
        }
        if self.hysteresis_down < 0.0 || self.hysteresis_up < self.hysteresis_down {
            return Err(SubharmonicError::InvalidHysteresisRange);
        }
        if self.min_period_samples < 4 || self.min_period_samples >= self.max_period_samples {
            return Err(SubharmonicError::InvalidPeriodBounds);
        }
        if self.pitch_lock_inertia < 0.0 || self.pitch_lock_inertia > 0.995 {
            return Err(SubharmonicError::InvalidPitchLockInertia);
        }
        if self.env_attack_ms < 0.05
            || self.env_attack_ms > 500.0
            || self.env_release_ms < 1.0
            || self.env_release_ms > 4_000.0
            || self.env_hold_ms < 0.0
            || self.env_hold_ms > 1_000.0
        {
            return Err(SubharmonicError::InvalidEnvelopeTiming);
        }
        if self.env_sensitivity < 0.0 || self.env_sensitivity > 4.0 {
            return Err(SubharmonicError::InvalidEnvelopeSensitivity);
        }
        if self.env_curve_exponent < 0.25 || self.env_curve_exponent > 4.0 {
            return Err(SubharmonicError::InvalidEnvelopeExponent);
        }
        if self.env_gate_threshold_db < -120.0 || self.env_gate_threshold_db > 0.0 {
            return Err(SubharmonicError::InvalidGateThreshold);
        }
        if self.env_duck_depth < 0.0 || self.env_duck_depth > 1.0 {
            return Err(SubharmonicError::InvalidDuckDepth);
        }
        if self.drive_db < -12.0 || self.drive_db > 36.0 {
            return Err(SubharmonicError::InvalidDriveDb);
        }
        if self.bias_offset < -0.5 || self.bias_offset > 0.5 {
            return Err(SubharmonicError::InvalidBiasOffset);
        }
        if self.param_smooth_ms < 0.1 || self.param_smooth_ms > 500.0 {
            return Err(SubharmonicError::InvalidSmoothMs);
        }
        if self.output_gain_db < -48.0 || self.output_gain_db > 24.0 {
            return Err(SubharmonicError::InvalidOutputGainDb);
        }
        if self.ceiling_db < -24.0 || self.ceiling_db > 0.0 {
            return Err(SubharmonicError::InvalidCeilingDb);
        }
        if self.stereo_sub_mono_width < 0.0 || self.stereo_sub_mono_width > 1.0 {
            return Err(SubharmonicError::InvalidStereoWidth);
        }
        if !self.phase_offset_oct1_rad.is_finite() || !self.phase_offset_oct2_rad.is_finite() {
            return Err(SubharmonicError::InvalidPhaseOffset);
        }
        Ok(())
    }

    pub fn config_hash_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv_update_f64(&mut h, self.sample_rate_hz);
        fnv_update_u64(&mut h, self.topology as u64);
        fnv_update_u64(&mut h, self.wave_shape as u64);
        fnv_update_u64(&mut h, self.tracking_mode as u64);
        fnv_update_u64(&mut h, self.crossover_slope as u64);
        fnv_update_u64(&mut h, self.stereo_link as u64);
        fnv_update_u64(&mut h, self.saturation as u64);
        fnv_update_u64(&mut h, self.limiter_mode as u64);
        fnv_update_f64(&mut h, self.detect_hpf_hz);
        fnv_update_f64(&mut h, self.detect_lpf_hz);
        fnv_update_f64(&mut h, self.sub_crossover_hz);
        fnv_update_f64(&mut h, self.sub_post_lpf_hz);
        fnv_update_f64(&mut h, self.output_hpf_hz);
        fnv_update_f64(&mut h, self.dry_low_cut_hz);
        fnv_update_f64(&mut h, self.dc_block_hz);
        fnv_update_f64(&mut h, self.oct1_level);
        fnv_update_f64(&mut h, self.oct2_level);
        fnv_update_f64(&mut h, self.fifth_sub_level);
        fnv_update_f64(&mut h, self.direct_level);
        fnv_update_f64(&mut h, self.wet_mix);
        fnv_update_f64(&mut h, self.dry_mix);
        fnv_update_f64(&mut h, self.phase_offset_oct1_rad);
        fnv_update_f64(&mut h, self.phase_offset_oct2_rad);
        fnv_update_f64(&mut h, self.oct1_duty_cycle);
        fnv_update_f64(&mut h, self.oct2_duty_cycle);
        fnv_update_u64(&mut h, if self.invert_sub_polarity { 1 } else { 0 });
        fnv_update_f64(&mut h, self.hysteresis_up);
        fnv_update_f64(&mut h, self.hysteresis_down);
        fnv_update_u64(&mut h, self.min_period_samples as u64);
        fnv_update_u64(&mut h, self.max_period_samples as u64);
        fnv_update_f64(&mut h, self.pitch_lock_inertia);
        fnv_update_f64(&mut h, self.env_attack_ms);
        fnv_update_f64(&mut h, self.env_release_ms);
        fnv_update_f64(&mut h, self.env_hold_ms);
        fnv_update_f64(&mut h, self.env_sensitivity);
        fnv_update_f64(&mut h, self.env_gate_threshold_db);
        fnv_update_f64(&mut h, self.env_duck_depth);
        fnv_update_f64(&mut h, self.env_curve_exponent);
        fnv_update_f64(&mut h, self.drive_db);
        fnv_update_f64(&mut h, self.bias_offset);
        fnv_update_f64(&mut h, self.param_smooth_ms);
        fnv_update_f64(&mut h, self.output_gain_db);
        fnv_update_f64(&mut h, self.ceiling_db);
        fnv_update_f64(&mut h, self.stereo_sub_mono_width);
        h
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smooth_ms: f64) -> Self {
        let mut s = Self {
            current: sanitize_f64(initial),
            target: sanitize_f64(initial),
            coeff: 0.0,
        };
        s.set_time_ms(sample_rate_hz, smooth_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f64, smooth_ms: f64) {
        let tau = max_f64(smooth_ms * 0.001, 1.0e-5) * max_f64(sample_rate_hz, 1.0);
        self.coeff = exp_approx_f64(-1.0 / tau);
    }

    fn set_target(&mut self, target: f64) {
        self.target = sanitize_f64(target);
    }

    fn snap(&mut self, value: f64) {
        let clean = sanitize_f64(value);
        self.current = clean;
        self.target = clean;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut b = Self {
            r: 0.995,
            x1: 0.0,
            y1: 0.0,
        };
        b.configure(sample_rate_hz, cutoff_hz);
        b
    }

    fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = MATH_TAU_F64 * clamp_f64(cutoff_hz, 2.0, 100.0) / max_f64(sample_rate_hz, 1.0);
        self.r = clamp_f64(exp_approx_f64(-omega), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = sanitize_f64(y);
        self.y1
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let sr = max_f64(sample_rate_hz, 1.0);
        let f = clamp_f64(freq_hz, 5.0, sr * 0.48);
        let q_safe = max_f64(q, 0.1);
        let w0 = MATH_TAU_F64 * f / sr;
        let cos_w0 = cos_approx_f64(w0);
        let alpha = sin_approx_f64(w0) / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let omc = 1.0 - cos_w0;
        Self {
            b0: (omc * 0.5) * inv_a0,
            b1: omc * inv_a0,
            b2: (omc * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn high_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let sr = max_f64(sample_rate_hz, 1.0);
        let f = clamp_f64(freq_hz, 5.0, sr * 0.48);
        let q_safe = max_f64(q, 0.1);
        let w0 = MATH_TAU_F64 * f / sr;
        let cos_w0 = cos_approx_f64(w0);
        let alpha = sin_approx_f64(w0) / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let opc = 1.0 + cos_w0;
        Self {
            b0: (opc * 0.5) * inv_a0,
            b1: -opc * inv_a0,
            b2: (opc * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn is_stable(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && abs_f64(self.a2) < 1.0
            && abs_f64(self.a1) < 1.0 + self.a2
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadFilter {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        if coeffs.is_stable() {
            self.coeffs = coeffs;
        } else {
            self.coeffs = BiquadCoeffs::identity();
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let c = self.coeffs;
        let y = c.b0 * x + self.z1;
        let nz1 = c.b1 * x - c.a1 * y + self.z2;
        let nz2 = c.b2 * x - c.a2 * y;
        self.z1 = sanitize_f64(nz1);
        self.z2 = sanitize_f64(nz2);
        sanitize_f64(y)
    }
}

#[derive(Clone, Copy, Debug)]
struct LinkwitzRileyCrossover {
    slope: CrossoverSlope,
    lp1: BiquadFilter,
    lp2: BiquadFilter,
    hp1: BiquadFilter,
    hp2: BiquadFilter,
}

impl LinkwitzRileyCrossover {
    fn new(sample_rate_hz: f64, freq_hz: f64, slope: CrossoverSlope) -> Self {
        let mut xo = Self {
            slope,
            lp1: BiquadFilter::new(BiquadCoeffs::identity()),
            lp2: BiquadFilter::new(BiquadCoeffs::identity()),
            hp1: BiquadFilter::new(BiquadCoeffs::identity()),
            hp2: BiquadFilter::new(BiquadCoeffs::identity()),
        };
        xo.configure(sample_rate_hz, freq_hz, slope);
        xo
    }

    fn configure(&mut self, sample_rate_hz: f64, freq_hz: f64, slope: CrossoverSlope) {
        self.slope = slope;
        let q = match slope {
            CrossoverSlope::SecondOrder12dB => 0.5,
            CrossoverSlope::FourthOrder24dB => 0.707_106_781_186_547_6,
        };
        let lp = BiquadCoeffs::low_pass(sample_rate_hz, freq_hz, q);
        let hp = BiquadCoeffs::high_pass(sample_rate_hz, freq_hz, q);
        self.lp1.set_coeffs(lp);
        self.lp2.set_coeffs(lp);
        self.hp1.set_coeffs(hp);
        self.hp2.set_coeffs(hp);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        match self.slope {
            CrossoverSlope::SecondOrder12dB => {
                let lo = self.lp1.process(x);
                let hi = -self.hp1.process(x);
                (lo, hi)
            }
            CrossoverSlope::FourthOrder24dB => {
                let lo = self.lp2.process(self.lp1.process(x));
                let hi = self.hp2.process(self.hp1.process(x));
                (lo, hi)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct EnvelopeFollower {
    mode: TrackingMode,
    attack_coeff: f64,
    release_coeff: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    hold_samples_target: usize,
    hold_counter: usize,
    sensitivity: f64,
    gate_threshold_lin: f64,
    curve_exponent: f64,
    env_fast: f64,
    env_slow: f64,
    rms_sq: f64,
    gate_gain: f64,
    gate_open: bool,
    output: f64,
}

impl EnvelopeFollower {
    fn new(cfg: &SubharmonicConfig) -> Self {
        let mut ef = Self {
            mode: cfg.tracking_mode,
            attack_coeff: 0.9,
            release_coeff: 0.999,
            fast_attack_coeff: 0.7,
            fast_release_coeff: 0.99,
            hold_samples_target: 0,
            hold_counter: 0,
            sensitivity: 1.0,
            gate_threshold_lin: 0.001,
            curve_exponent: 1.0,
            env_fast: 0.0,
            env_slow: 0.0,
            rms_sq: 0.0,
            gate_gain: 0.0,
            gate_open: false,
            output: 0.0,
        };
        ef.configure(cfg);
        ef
    }

    fn time_to_coeff(sample_rate_hz: f64, ms: f64) -> f64 {
        let samples = max_f64(sample_rate_hz * max_f64(ms, 0.05) * 0.001, 1.0);
        exp_approx_f64(-1.0 / samples)
    }

    fn configure(&mut self, cfg: &SubharmonicConfig) {
        self.mode = cfg.tracking_mode;
        self.attack_coeff = Self::time_to_coeff(cfg.sample_rate_hz, cfg.env_attack_ms);
        self.release_coeff = Self::time_to_coeff(cfg.sample_rate_hz, cfg.env_release_ms);
        self.fast_attack_coeff =
            Self::time_to_coeff(cfg.sample_rate_hz, max_f64(cfg.env_attack_ms * 0.35, 0.1));
        self.fast_release_coeff =
            Self::time_to_coeff(cfg.sample_rate_hz, max_f64(cfg.env_release_ms * 0.28, 2.0));
        self.hold_samples_target =
            max_f64(cfg.sample_rate_hz * cfg.env_hold_ms * 0.001, 0.0) as usize;
        self.sensitivity = cfg.env_sensitivity;
        self.gate_threshold_lin = db_to_linear(cfg.env_gate_threshold_db);
        self.curve_exponent = cfg.env_curve_exponent;
    }

    fn reset(&mut self) {
        self.hold_counter = 0;
        self.env_fast = 0.0;
        self.env_slow = 0.0;
        self.rms_sq = 0.0;
        self.gate_gain = 0.0;
        self.gate_open = false;
        self.output = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> (f64, bool) {
        let mag = abs_f64(x);
        if mag > self.env_fast {
            self.env_fast =
                self.fast_attack_coeff * self.env_fast + (1.0 - self.fast_attack_coeff) * mag;
        } else {
            self.env_fast =
                self.fast_release_coeff * self.env_fast + (1.0 - self.fast_release_coeff) * mag;
        }

        if mag > self.env_slow {
            self.env_slow = self.attack_coeff * self.env_slow + (1.0 - self.attack_coeff) * mag;
            self.hold_counter = self.hold_samples_target;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.env_slow = self.release_coeff * self.env_slow + (1.0 - self.release_coeff) * mag;
        }

        let sq = x * x;
        let rms_c = if sq > self.rms_sq {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_sq = sanitize_f64(rms_c * self.rms_sq + (1.0 - rms_c) * sq);
        let rms = sqrt_approx_f64(self.rms_sq);

        let raw = match self.mode {
            TrackingMode::PeakFast => self.env_fast,
            TrackingMode::RmsSmooth => rms,
            TrackingMode::DualEnvelope => 0.45 * self.env_fast + 0.55 * self.env_slow,
            TrackingMode::AdaptiveTransient => {
                let transient = max_f64(self.env_fast - self.env_slow, 0.0);
                self.env_slow + 0.65 * transient
            }
            TrackingMode::HybridFollow => 0.35 * self.env_fast + 0.35 * self.env_slow + 0.30 * rms,
        };

        let open_thresh = self.gate_threshold_lin;
        let close_thresh = open_thresh * 0.72;
        if self.gate_open {
            if raw < close_thresh {
                self.gate_open = false;
            }
        } else if raw >= open_thresh {
            self.gate_open = true;
        }

        let target_gate = if self.gate_open { 1.0 } else { 0.0 };
        let gate_c = if target_gate > self.gate_gain {
            0.75
        } else {
            0.992
        };
        self.gate_gain = target_gate + gate_c * (self.gate_gain - target_gate);

        let scaled = clamp_f64(raw * self.sensitivity, 0.0, 1.0);
        let shaped = if scaled <= MATH_EPS_F64 {
            0.0
        } else {
            pow_positive_f64(scaled, self.curve_exponent)
        };
        self.output = clamp_f64(shaped * self.gate_gain, 0.0, 1.0);
        (self.output, self.gate_open)
    }
}

#[derive(Clone, Copy, Debug)]
struct SchmittTrigger {
    thresh_up: f64,
    thresh_down: f64,
    min_period: usize,
    max_period: usize,
    inertia: f64,
    high: bool,
    samples_since_edge: usize,
    smoothed_period: f64,
    valid_lock: bool,
    crossing_count: u64,
}

impl SchmittTrigger {
    fn new(cfg: &SubharmonicConfig) -> Self {
        let mut st = Self {
            thresh_up: cfg.hysteresis_up,
            thresh_down: cfg.hysteresis_down,
            min_period: cfg.min_period_samples,
            max_period: cfg.max_period_samples,
            inertia: cfg.pitch_lock_inertia,
            high: false,
            samples_since_edge: 0,
            smoothed_period: 240.0,
            valid_lock: false,
            crossing_count: 0,
        };
        st.configure(cfg);
        st
    }

    fn configure(&mut self, cfg: &SubharmonicConfig) {
        self.thresh_up = cfg.hysteresis_up;
        self.thresh_down = cfg.hysteresis_down;
        self.min_period = cfg.min_period_samples;
        self.max_period = cfg.max_period_samples;
        self.inertia = cfg.pitch_lock_inertia;
    }

    fn reset(&mut self) {
        self.high = false;
        self.samples_since_edge = 0;
        self.smoothed_period = max_f64(self.min_period as f64 * 4.0, 160.0);
        self.valid_lock = false;
        self.crossing_count = 0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> bool {
        self.samples_since_edge = self.samples_since_edge.saturating_add(1);
        if self.samples_since_edge > self.max_period {
            self.valid_lock = false;
            self.samples_since_edge = self.max_period;
        }
        let mut rising_edge = false;
        if !self.high && x >= self.thresh_up && self.samples_since_edge >= self.min_period {
            self.high = true;
            let p = clamp_f64(
                self.samples_since_edge as f64,
                self.min_period as f64,
                self.max_period as f64,
            );
            if self.valid_lock {
                self.smoothed_period =
                    self.inertia * self.smoothed_period + (1.0 - self.inertia) * p;
            } else {
                self.smoothed_period = p;
                self.valid_lock = true;
            }
            self.samples_since_edge = 0;
            self.crossing_count = self.crossing_count.saturating_add(1);
            rising_edge = true;
        } else if self.high && x <= -self.thresh_down {
            self.high = false;
        }
        rising_edge
    }

    #[inline]
    fn estimated_freq_hz(&self, sample_rate_hz: f64) -> f64 {
        if !self.valid_lock || self.smoothed_period < 1.0 {
            0.0
        } else {
            sample_rate_hz / self.smoothed_period
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct OctaveDividerCore {
    topology: SubharmonicTopology,
    wave_shape: SubWaveShape,
    oct1_state: bool,
    oct2_state: bool,
    oct1_phase: f64,
    oct2_phase: f64,
    fifth_phase: f64,
    oct1_duty: f64,
    oct2_duty: f64,
    oct1_offset_rad: f64,
    oct2_offset_rad: f64,
    invert_polarity: bool,
    last_oct1_out: f64,
    last_oct2_out: f64,
    last_fifth_out: f64,
}

impl OctaveDividerCore {
    fn new(cfg: &SubharmonicConfig) -> Self {
        Self {
            topology: cfg.topology,
            wave_shape: cfg.wave_shape,
            oct1_state: false,
            oct2_state: false,
            oct1_phase: 0.0,
            oct2_phase: 0.0,
            fifth_phase: 0.0,
            oct1_duty: cfg.oct1_duty_cycle,
            oct2_duty: cfg.oct2_duty_cycle,
            oct1_offset_rad: cfg.phase_offset_oct1_rad,
            oct2_offset_rad: cfg.phase_offset_oct2_rad,
            invert_polarity: cfg.invert_sub_polarity,
            last_oct1_out: 0.0,
            last_oct2_out: 0.0,
            last_fifth_out: 0.0,
        }
    }

    fn configure(&mut self, cfg: &SubharmonicConfig) {
        self.topology = cfg.topology;
        self.wave_shape = cfg.wave_shape;
        self.oct1_duty = cfg.oct1_duty_cycle;
        self.oct2_duty = cfg.oct2_duty_cycle;
        self.oct1_offset_rad = cfg.phase_offset_oct1_rad;
        self.oct2_offset_rad = cfg.phase_offset_oct2_rad;
        self.invert_polarity = cfg.invert_sub_polarity;
    }

    fn reset(&mut self) {
        self.oct1_state = false;
        self.oct2_state = false;
        self.oct1_phase = 0.0;
        self.oct2_phase = 0.0;
        self.fifth_phase = 0.0;
        self.last_oct1_out = 0.0;
        self.last_oct2_out = 0.0;
        self.last_fifth_out = 0.0;
    }

    #[inline]
    fn shape_wave(shape: SubWaveShape, phase_rad: f64, duty: f64) -> f64 {
        let wrapped = wrap_angle_rad(phase_rad);
        let norm = (wrapped + MATH_PI_F64) / MATH_TAU_F64;
        match shape {
            SubWaveShape::PureSine => sin_approx_f64(wrapped),
            SubWaveShape::WarmTriangle => {
                if norm < 0.5 {
                    4.0 * norm - 1.0
                } else {
                    3.0 - 4.0 * norm
                }
            }
            SubWaveShape::SoftClippedSquare => {
                let s = sin_approx_f64(wrapped);
                tanh_approx_f64(s * 3.8)
            }
            SubWaveShape::OddHarmonicSaw => {
                let h1 = sin_approx_f64(wrapped);
                let h2 = 0.42 * sin_approx_f64(2.0 * wrapped);
                let h3 = 0.25 * sin_approx_f64(3.0 * wrapped);
                clamp_f64((h1 + h2 + h3) * 0.72, -1.0, 1.0)
            }
            SubWaveShape::FilteredPulse => {
                let edge = 0.04;
                if norm < duty {
                    let dist = min_f64(norm, duty - norm);
                    if dist < edge { dist / edge } else { 1.0 }
                } else {
                    let dist = min_f64(norm - duty, 1.0 - norm);
                    if dist < edge { -(dist / edge) } else { -1.0 }
                }
            }
        }
    }

    #[inline]
    fn step(
        &mut self,
        rising_edge: bool,
        smoothed_period: f64,
        valid_lock: bool,
    ) -> (f64, f64, f64) {
        if rising_edge {
            self.oct1_state = !self.oct1_state;
            if self.oct1_state {
                self.oct2_state = !self.oct2_state;
            }
            if matches!(
                self.topology,
                SubharmonicTopology::ZeroCrossPhaseLock | SubharmonicTopology::HybridSubHarmonic
            ) {
                let target1 = if self.oct1_state { 0.0 } else { MATH_PI_F64 };
                let err1 = wrap_angle_rad(target1 - self.oct1_phase);
                self.oct1_phase = wrap_angle_rad(self.oct1_phase + err1 * 0.35);
                let target2 = if self.oct2_state {
                    if self.oct1_state {
                        0.0
                    } else {
                        MATH_PI_F64 * 0.5
                    }
                } else if self.oct1_state {
                    MATH_PI_F64
                } else {
                    -MATH_PI_F64 * 0.5
                };
                let err2 = wrap_angle_rad(target2 - self.oct2_phase);
                self.oct2_phase = wrap_angle_rad(self.oct2_phase + err2 * 0.25);
            }
        }

        if valid_lock && smoothed_period >= 4.0 {
            let inc_f0 = MATH_TAU_F64 / smoothed_period;
            self.oct1_phase = wrap_angle_rad(self.oct1_phase + inc_f0 * 0.5);
            self.oct2_phase = wrap_angle_rad(self.oct2_phase + inc_f0 * 0.25);
            self.fifth_phase = wrap_angle_rad(self.fifth_phase + inc_f0 * 0.75);
        }

        let ff1 = if self.oct1_state { 1.0 } else { -1.0 };
        let ff2 = if self.oct2_state { 1.0 } else { -1.0 };
        let w1 = Self::shape_wave(
            self.wave_shape,
            self.oct1_phase + self.oct1_offset_rad,
            self.oct1_duty,
        );
        let w2 = Self::shape_wave(
            self.wave_shape,
            self.oct2_phase + self.oct2_offset_rad,
            self.oct2_duty,
        );
        let wf = sin_approx_f64(self.fifth_phase);

        let (o1, o2, o5) = match self.topology {
            SubharmonicTopology::ClassicFlipFlop => (ff1, ff2, wf * 0.5),
            SubharmonicTopology::ZeroCrossPhaseLock => (w1, w2, wf),
            SubharmonicTopology::DualBandSynth => {
                (0.65 * w1 + 0.35 * ff1, 0.70 * w2 + 0.30 * ff2, wf)
            }
            SubharmonicTopology::AnalogSquareBlend => (
                0.45 * w1 + 0.55 * ff1,
                0.40 * w2 + 0.60 * ff2,
                0.6 * wf + 0.4 * ff1,
            ),
            SubharmonicTopology::HybridSubHarmonic => {
                (0.80 * w1 + 0.20 * ff1, 0.75 * w2 + 0.25 * ff2, wf)
            }
        };

        let sign = if self.invert_polarity { -1.0 } else { 1.0 };
        self.last_oct1_out = sanitize_f64(o1 * sign);
        self.last_oct2_out = sanitize_f64(o2 * sign);
        self.last_fifth_out = sanitize_f64(o5 * sign);
        (self.last_oct1_out, self.last_oct2_out, self.last_fifth_out)
    }
}

#[derive(Clone, Copy, Debug)]
struct SubharmonicSaturator {
    curve: SaturationCurve,
    drive_lin: f64,
    bias: f64,
}

impl SubharmonicSaturator {
    fn new(curve: SaturationCurve, drive_db: f64, bias: f64) -> Self {
        Self {
            curve,
            drive_lin: db_to_linear(drive_db),
            bias: clamp_f64(bias, -0.5, 0.5),
        }
    }

    fn configure(&mut self, curve: SaturationCurve, drive_db: f64, bias: f64) {
        self.curve = curve;
        self.drive_lin = db_to_linear(drive_db);
        self.bias = clamp_f64(bias, -0.5, 0.5);
    }

    #[inline]
    fn shape_core(&self, x: f64) -> f64 {
        match self.curve {
            SaturationCurve::SoftTanh => tanh_approx_f64(x),
            SaturationCurve::WarmTube => {
                if x >= 0.0 {
                    tanh_approx_f64(x * 1.15)
                } else {
                    tanh_approx_f64(x * 0.92) * 0.96
                }
            }
            SaturationCurve::TapeAsymmetric => {
                let d = x + self.bias * 0.45;
                let a = tanh_approx_f64(d);
                let b = tanh_approx_f64(self.bias * 0.45);
                clamp_f64(a - b, -1.0, 1.0)
            }
            SaturationCurve::FoldbackMild => {
                let s = clamp_f64(x, -2.5, 2.5);
                if s > 1.0 {
                    2.0 - s
                } else if s < -1.0 {
                    -2.0 - s
                } else {
                    s
                }
            }
            SaturationCurve::HardClamp => clamp_f64(x, -1.0, 1.0),
        }
    }

    #[inline]
    fn process(&self, x: f64) -> f64 {
        let driven = sanitize_f64(x) * self.drive_lin;
        let out = self.shape_core(driven);
        let norm = max_f64(tanh_approx_f64(max_f64(self.drive_lin, 0.25)), 0.25);
        sanitize_f64(out / norm * min_f64(norm, 1.0))
    }
}

#[derive(Clone, Copy, Debug)]
struct OutputCeilingLimiter {
    mode: LimiterMode,
    ceiling_lin: f64,
    gain: f64,
    release_coeff: f64,
    last_gr_db: f64,
}

impl OutputCeilingLimiter {
    fn new(mode: LimiterMode, ceiling_db: f64, sample_rate_hz: f64) -> Self {
        let mut lim = Self {
            mode,
            ceiling_lin: db_to_linear(ceiling_db),
            gain: 1.0,
            release_coeff: 0.995,
            last_gr_db: 0.0,
        };
        lim.configure(mode, ceiling_db, sample_rate_hz);
        lim
    }

    fn configure(&mut self, mode: LimiterMode, ceiling_db: f64, sample_rate_hz: f64) {
        self.mode = mode;
        self.ceiling_lin = max_f64(db_to_linear(ceiling_db), 1.0e-4);
        let rel_samples = max_f64(sample_rate_hz * 0.045, 16.0);
        self.release_coeff = exp_approx_f64(-1.0 / rel_samples);
    }

    fn reset(&mut self) {
        self.gain = 1.0;
        self.last_gr_db = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let clean = sanitize_f64(x);
        match self.mode {
            LimiterMode::Off => {
                self.gain = 1.0;
                self.last_gr_db = 0.0;
                clean
            }
            LimiterMode::SoftCeiling => {
                let norm = clean / self.ceiling_lin;
                let shaped = tanh_approx_f64(norm) * self.ceiling_lin;
                let ratio = if abs_f64(clean) > MATH_EPS_F64 {
                    min_f64(abs_f64(shaped / clean), 1.0)
                } else {
                    1.0
                };
                self.gain = ratio;
                self.last_gr_db = linear_to_db(ratio);
                shaped
            }
            LimiterMode::LookaheadFreePeak => {
                let peak = abs_f64(clean);
                let target_g = if peak > self.ceiling_lin {
                    self.ceiling_lin / peak
                } else {
                    1.0
                };
                if target_g < self.gain {
                    self.gain = target_g;
                } else {
                    self.gain =
                        self.release_coeff * self.gain + (1.0 - self.release_coeff) * target_g;
                }
                self.last_gr_db = linear_to_db(self.gain);
                clamp_f64(clean * self.gain, -self.ceiling_lin, self.ceiling_lin)
            }
            LimiterMode::TrueClipGuard => {
                let clipped = clamp_f64(clean, -self.ceiling_lin, self.ceiling_lin);
                let ratio = if abs_f64(clean) > self.ceiling_lin {
                    self.ceiling_lin / abs_f64(clean)
                } else {
                    1.0
                };
                self.gain = ratio;
                self.last_gr_db = linear_to_db(ratio);
                clipped
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeterSnapshot {
    pub dry_rms_db: f64,
    pub dry_peak_db: f64,
    pub wet_rms_db: f64,
    pub wet_peak_db: f64,
    pub out_rms_db: f64,
    pub out_peak_db: f64,
    pub crest_factor_db: f64,
    pub tracked_envelope: f64,
    pub estimated_freq_hz: f64,
    pub gate_open_ratio: f64,
    pub dc_offset: f64,
    pub limiter_gr_db: f64,
    pub phase_correlation: f64,
    pub oct1_state: bool,
    pub oct2_state: bool,
    pub non_finite_hits: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct SubharmonicTelemetry {
    dry_sq_sum: f64,
    wet_sq_sum: f64,
    out_sq_sum: f64,
    dry_peak: f64,
    wet_peak: f64,
    out_peak: f64,
    env_last: f64,
    freq_last_hz: f64,
    gate_open_frames: u64,
    dc_sum: f64,
    gr_min_db: f64,
    lr_prod_sum: f64,
    l_sq_sum: f64,
    r_sq_sum: f64,
    oct1_state: bool,
    oct2_state: bool,
    non_finite_hits: u64,
    frames: u64,
}

impl SubharmonicTelemetry {
    fn new() -> Self {
        Self {
            dry_sq_sum: 0.0,
            wet_sq_sum: 0.0,
            out_sq_sum: 0.0,
            dry_peak: 0.0,
            wet_peak: 0.0,
            out_peak: 0.0,
            env_last: 0.0,
            freq_last_hz: 0.0,
            gate_open_frames: 0,
            dc_sum: 0.0,
            gr_min_db: 0.0,
            lr_prod_sum: 0.0,
            l_sq_sum: 0.0,
            r_sq_sum: 0.0,
            oct1_state: false,
            oct2_state: false,
            non_finite_hits: 0,
            frames: 0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    #[inline]
    fn record_frame(
        &mut self,
        dry_l: f64,
        dry_r: f64,
        wet_l: f64,
        wet_r: f64,
        out_l: f64,
        out_r: f64,
        env: f64,
        freq_hz: f64,
        gate_open: bool,
        gr_db: f64,
        oct1_state: bool,
        oct2_state: bool,
    ) {
        let dry_m = 0.5 * (dry_l + dry_r);
        let wet_m = 0.5 * (wet_l + wet_r);
        let out_m = 0.5 * (out_l + out_r);
        self.dry_sq_sum += 0.5 * (dry_l * dry_l + dry_r * dry_r);
        self.wet_sq_sum += 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.out_sq_sum += 0.5 * (out_l * out_l + out_r * out_r);
        self.dry_peak = max_f64(self.dry_peak, max_f64(abs_f64(dry_l), abs_f64(dry_r)));
        self.wet_peak = max_f64(self.wet_peak, max_f64(abs_f64(wet_l), abs_f64(wet_r)));
        self.out_peak = max_f64(self.out_peak, max_f64(abs_f64(out_l), abs_f64(out_r)));
        self.env_last = env;
        self.freq_last_hz = freq_hz;
        if gate_open {
            self.gate_open_frames = self.gate_open_frames.saturating_add(1);
        }
        self.dc_sum += out_m + 0.0 * dry_m + 0.0 * wet_m;
        if gr_db < self.gr_min_db {
            self.gr_min_db = gr_db;
        }
        self.lr_prod_sum += out_l * out_r;
        self.l_sq_sum += out_l * out_l;
        self.r_sq_sum += out_r * out_r;
        self.oct1_state = oct1_state;
        self.oct2_state = oct2_state;
        self.frames = self.frames.saturating_add(1);
    }

    fn snapshot(&self) -> MeterSnapshot {
        if self.frames == 0 {
            return MeterSnapshot::default();
        }
        let inv_n = 1.0 / (self.frames as f64);
        let dry_rms = sqrt_approx_f64(self.dry_sq_sum * inv_n);
        let wet_rms = sqrt_approx_f64(self.wet_sq_sum * inv_n);
        let out_rms = sqrt_approx_f64(self.out_sq_sum * inv_n);
        let out_rms_db = linear_to_db(out_rms);
        let out_peak_db = linear_to_db(self.out_peak);
        let corr_den = sqrt_approx_f64(self.l_sq_sum * self.r_sq_sum);
        let corr = if corr_den > MATH_EPS_F64 {
            clamp_f64(self.lr_prod_sum / corr_den, -1.0, 1.0)
        } else {
            1.0
        };
        MeterSnapshot {
            dry_rms_db: linear_to_db(dry_rms),
            dry_peak_db: linear_to_db(self.dry_peak),
            wet_rms_db: linear_to_db(wet_rms),
            wet_peak_db: linear_to_db(self.wet_peak),
            out_rms_db,
            out_peak_db,
            crest_factor_db: out_peak_db - out_rms_db,
            tracked_envelope: self.env_last,
            estimated_freq_hz: self.freq_last_hz,
            gate_open_ratio: (self.gate_open_frames as f64) * inv_n,
            dc_offset: self.dc_sum * inv_n,
            limiter_gr_db: self.gr_min_db,
            phase_correlation: corr,
            oct1_state: self.oct1_state,
            oct2_state: self.oct2_state,
            non_finite_hits: self.non_finite_hits,
            processed_frames: self.frames,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SubharmonicChannel {
    dc_blocker: DcBlocker,
    detect_hpf: BiquadFilter,
    detect_lpf: BiquadFilter,
    crossover: LinkwitzRileyCrossover,
    sub_post_lpf: BiquadFilter,
    dry_low_cut: BiquadFilter,
    dry_low_cut_enabled: bool,
    output_hpf: BiquadFilter,
    schmitt: SchmittTrigger,
    divider: OctaveDividerCore,
    env: EnvelopeFollower,
    saturator: SubharmonicSaturator,
    limiter: OutputCeilingLimiter,
    oct1_smooth: ParamSmoother,
    oct2_smooth: ParamSmoother,
    fifth_smooth: ParamSmoother,
    direct_smooth: ParamSmoother,
    wet_smooth: ParamSmoother,
    dry_smooth: ParamSmoother,
    out_gain_smooth: ParamSmoother,
    duck_smooth: ParamSmoother,
    last_sub_wet: f64,
    last_dry_sig: f64,
    last_env: f64,
    last_gate_open: bool,
    last_freq_hz: f64,
}

impl SubharmonicChannel {
    fn new(cfg: &SubharmonicConfig) -> Self {
        let dry_enabled = cfg.dry_low_cut_hz >= 5.0;
        let dry_coeffs = if dry_enabled {
            BiquadCoeffs::high_pass(
                cfg.sample_rate_hz,
                cfg.dry_low_cut_hz,
                0.707_106_781_186_547_6,
            )
        } else {
            BiquadCoeffs::identity()
        };
        Self {
            dc_blocker: DcBlocker::new(cfg.sample_rate_hz, cfg.dc_block_hz),
            detect_hpf: BiquadFilter::new(BiquadCoeffs::high_pass(
                cfg.sample_rate_hz,
                cfg.detect_hpf_hz,
                0.707_106_781_186_547_6,
            )),
            detect_lpf: BiquadFilter::new(BiquadCoeffs::low_pass(
                cfg.sample_rate_hz,
                cfg.detect_lpf_hz,
                0.707_106_781_186_547_6,
            )),
            crossover: LinkwitzRileyCrossover::new(
                cfg.sample_rate_hz,
                cfg.sub_crossover_hz,
                cfg.crossover_slope,
            ),
            sub_post_lpf: BiquadFilter::new(BiquadCoeffs::low_pass(
                cfg.sample_rate_hz,
                cfg.sub_post_lpf_hz,
                0.707_106_781_186_547_6,
            )),
            dry_low_cut: BiquadFilter::new(dry_coeffs),
            dry_low_cut_enabled: dry_enabled,
            output_hpf: BiquadFilter::new(BiquadCoeffs::high_pass(
                cfg.sample_rate_hz,
                cfg.output_hpf_hz,
                0.707_106_781_186_547_6,
            )),
            schmitt: SchmittTrigger::new(cfg),
            divider: OctaveDividerCore::new(cfg),
            env: EnvelopeFollower::new(cfg),
            saturator: SubharmonicSaturator::new(cfg.saturation, cfg.drive_db, cfg.bias_offset),
            limiter: OutputCeilingLimiter::new(
                cfg.limiter_mode,
                cfg.ceiling_db,
                cfg.sample_rate_hz,
            ),
            oct1_smooth: ParamSmoother::new(
                cfg.oct1_level,
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            oct2_smooth: ParamSmoother::new(
                cfg.oct2_level,
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            fifth_smooth: ParamSmoother::new(
                cfg.fifth_sub_level,
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            direct_smooth: ParamSmoother::new(
                cfg.direct_level,
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            wet_smooth: ParamSmoother::new(cfg.wet_mix, cfg.sample_rate_hz, cfg.param_smooth_ms),
            dry_smooth: ParamSmoother::new(cfg.dry_mix, cfg.sample_rate_hz, cfg.param_smooth_ms),
            out_gain_smooth: ParamSmoother::new(
                db_to_linear(cfg.output_gain_db),
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            duck_smooth: ParamSmoother::new(
                cfg.env_duck_depth,
                cfg.sample_rate_hz,
                cfg.param_smooth_ms,
            ),
            last_sub_wet: 0.0,
            last_dry_sig: 0.0,
            last_env: 0.0,
            last_gate_open: false,
            last_freq_hz: 0.0,
        }
    }

    fn apply_config(&mut self, cfg: &SubharmonicConfig) {
        self.dc_blocker
            .configure(cfg.sample_rate_hz, cfg.dc_block_hz);
        self.detect_hpf.set_coeffs(BiquadCoeffs::high_pass(
            cfg.sample_rate_hz,
            cfg.detect_hpf_hz,
            0.707_106_781_186_547_6,
        ));
        self.detect_lpf.set_coeffs(BiquadCoeffs::low_pass(
            cfg.sample_rate_hz,
            cfg.detect_lpf_hz,
            0.707_106_781_186_547_6,
        ));
        self.crossover.configure(
            cfg.sample_rate_hz,
            cfg.sub_crossover_hz,
            cfg.crossover_slope,
        );
        self.sub_post_lpf.set_coeffs(BiquadCoeffs::low_pass(
            cfg.sample_rate_hz,
            cfg.sub_post_lpf_hz,
            0.707_106_781_186_547_6,
        ));
        self.dry_low_cut_enabled = cfg.dry_low_cut_hz >= 5.0;
        let dry_coeffs = if self.dry_low_cut_enabled {
            BiquadCoeffs::high_pass(
                cfg.sample_rate_hz,
                cfg.dry_low_cut_hz,
                0.707_106_781_186_547_6,
            )
        } else {
            BiquadCoeffs::identity()
        };
        self.dry_low_cut.set_coeffs(dry_coeffs);
        self.output_hpf.set_coeffs(BiquadCoeffs::high_pass(
            cfg.sample_rate_hz,
            cfg.output_hpf_hz,
            0.707_106_781_186_547_6,
        ));
        self.schmitt.configure(cfg);
        self.divider.configure(cfg);
        self.env.configure(cfg);
        self.saturator
            .configure(cfg.saturation, cfg.drive_db, cfg.bias_offset);
        self.limiter
            .configure(cfg.limiter_mode, cfg.ceiling_db, cfg.sample_rate_hz);
        self.oct1_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.oct2_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.fifth_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.direct_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.wet_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.dry_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.out_gain_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.duck_smooth
            .set_time_ms(cfg.sample_rate_hz, cfg.param_smooth_ms);
        self.oct1_smooth.set_target(cfg.oct1_level);
        self.oct2_smooth.set_target(cfg.oct2_level);
        self.fifth_smooth.set_target(cfg.fifth_sub_level);
        self.direct_smooth.set_target(cfg.direct_level);
        self.wet_smooth.set_target(cfg.wet_mix);
        self.dry_smooth.set_target(cfg.dry_mix);
        self.out_gain_smooth
            .set_target(db_to_linear(cfg.output_gain_db));
        self.duck_smooth.set_target(cfg.env_duck_depth);
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.detect_hpf.reset();
        self.detect_lpf.reset();
        self.crossover.reset();
        self.sub_post_lpf.reset();
        self.dry_low_cut.reset();
        self.output_hpf.reset();
        self.schmitt.reset();
        self.divider.reset();
        self.env.reset();
        self.limiter.reset();
        self.oct1_smooth.snap(self.oct1_smooth.target);
        self.oct2_smooth.snap(self.oct2_smooth.target);
        self.fifth_smooth.snap(self.fifth_smooth.target);
        self.direct_smooth.snap(self.direct_smooth.target);
        self.wet_smooth.snap(self.wet_smooth.target);
        self.dry_smooth.snap(self.dry_smooth.target);
        self.out_gain_smooth.snap(self.out_gain_smooth.target);
        self.duck_smooth.snap(self.duck_smooth.target);
        self.last_sub_wet = 0.0;
        self.last_dry_sig = 0.0;
        self.last_env = 0.0;
        self.last_gate_open = false;
        self.last_freq_hz = 0.0;
    }

    #[inline]
    fn compute_sub_wet(
        &mut self,
        input: f64,
        detector_input: f64,
        sample_rate_hz: f64,
    ) -> (f64, f64) {
        let dc_clean = self.dc_blocker.process(input);
        let det_clean = self
            .detect_lpf
            .process(self.detect_hpf.process(detector_input));
        let (low_band, high_band) = self.crossover.split(dc_clean);
        let (env, gate_open) = self.env.process(det_clean);
        let rising = self.schmitt.process(det_clean);
        let (o1, o2, o5) = self.divider.step(
            rising,
            self.schmitt.smoothed_period,
            self.schmitt.valid_lock,
        );

        let g1 = self.oct1_smooth.next();
        let g2 = self.oct2_smooth.next();
        let g5 = self.fifth_smooth.next();
        let g_dir = self.direct_smooth.next();

        let synth_raw = o1 * g1 + o2 * g2 + o5 * g5;
        let synth_shaped = self.saturator.process(synth_raw * env);
        let synth_filtered = self.sub_post_lpf.process(synth_shaped);

        let duck = self.duck_smooth.next();
        let dry_duck_gain = 1.0 - clamp_f64(duck * env, 0.0, 0.95);
        let dry_base = if self.dry_low_cut_enabled {
            self.dry_low_cut.process(low_band) + high_band
        } else {
            dc_clean
        };
        let dry_out = dry_base * g_dir * dry_duck_gain;

        self.last_sub_wet = sanitize_f64(synth_filtered);
        self.last_dry_sig = sanitize_f64(dry_out);
        self.last_env = env;
        self.last_gate_open = gate_open;
        self.last_freq_hz = self.schmitt.estimated_freq_hz(sample_rate_hz);
        (self.last_dry_sig, self.last_sub_wet)
    }

    #[inline]
    fn finalize_mix(&mut self, dry_sig: f64, wet_sig: f64) -> f64 {
        let wet_mix = self.wet_smooth.next();
        let dry_mix = self.dry_smooth.next();
        let out_gain = self.out_gain_smooth.next();
        let mixed = (dry_sig * dry_mix + wet_sig * wet_mix) * out_gain;
        let protected = self.output_hpf.process(mixed);
        self.limiter.process(protected)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SubharmonicPresetBank {
    slots: [Option<SubharmonicConfig>; PRESET_BANK_CAPACITY],
}

impl Default for SubharmonicPresetBank {
    fn default() -> Self {
        Self::new()
    }
}

impl SubharmonicPresetBank {
    pub fn new() -> Self {
        Self {
            slots: [None; PRESET_BANK_CAPACITY],
        }
    }

    pub fn with_factory_defaults(sample_rate_hz: f64) -> Result<Self, SubharmonicError> {
        let mut bank = Self::new();
        bank.save(0, SubharmonicConfig::default_bass_enhancer(sample_rate_hz))?;
        bank.save(1, SubharmonicConfig::default_synth_octaver(sample_rate_hz))?;
        bank.save(
            2,
            SubharmonicConfig::default_kick_sub_anchor(sample_rate_hz),
        )?;
        bank.save(3, SubharmonicConfig::default_mono_maker_sub(sample_rate_hz))?;
        Ok(bank)
    }

    pub fn save(&mut self, index: usize, cfg: SubharmonicConfig) -> Result<(), SubharmonicError> {
        if index >= PRESET_BANK_CAPACITY {
            return Err(SubharmonicError::PresetIndexOutOfRange);
        }
        cfg.validate()?;
        self.slots[index] = Some(cfg);
        Ok(())
    }

    pub fn load(&self, index: usize) -> Result<SubharmonicConfig, SubharmonicError> {
        if index >= PRESET_BANK_CAPACITY {
            return Err(SubharmonicError::PresetIndexOutOfRange);
        }
        match self.slots[index] {
            Some(cfg) => Ok(cfg),
            None => Err(SubharmonicError::PresetSlotEmpty),
        }
    }

    pub fn clear(&mut self, index: usize) -> Result<(), SubharmonicError> {
        if index >= PRESET_BANK_CAPACITY {
            return Err(SubharmonicError::PresetIndexOutOfRange);
        }
        self.slots[index] = None;
        Ok(())
    }

    pub fn occupied_count(&self) -> usize {
        let mut count = 0usize;
        let mut idx = 0usize;
        while idx < PRESET_BANK_CAPACITY {
            if self.slots[idx].is_some() {
                count += 1;
            }
            idx += 1;
        }
        count
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelDiagnostics {
    pub estimated_freq_hz: f64,
    pub tracked_envelope: f64,
    pub gate_open: bool,
    pub oct1_state: bool,
    pub oct2_state: bool,
    pub limiter_gr_db: f64,
    pub last_wet: f64,
    pub last_dry: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessorDiagnostics {
    pub bypass: bool,
    pub sample_rate_hz: f64,
    pub left: ChannelDiagnostics,
    pub right: ChannelDiagnostics,
    pub state_hash: u64,
}

#[derive(Clone, Debug)]
pub struct SubharmonicBassProcessor {
    cfg: SubharmonicConfig,
    left: SubharmonicChannel,
    right: SubharmonicChannel,
    telemetry: SubharmonicTelemetry,
    presets: SubharmonicPresetBank,
    bypass: bool,
}

impl SubharmonicBassProcessor {
    pub fn new(cfg: SubharmonicConfig) -> Result<Self, SubharmonicError> {
        cfg.validate()?;
        let presets = SubharmonicPresetBank::with_factory_defaults(cfg.sample_rate_hz)?;
        Ok(Self {
            left: SubharmonicChannel::new(&cfg),
            right: SubharmonicChannel::new(&cfg),
            telemetry: SubharmonicTelemetry::new(),
            presets,
            bypass: false,
            cfg,
        })
    }

    pub fn default_48k() -> Result<Self, SubharmonicError> {
        Self::new(SubharmonicConfig::default_bass_enhancer(48_000.0))
    }

    pub fn config(&self) -> &SubharmonicConfig {
        &self.cfg
    }

    pub fn set_config(&mut self, cfg: SubharmonicConfig) -> Result<(), SubharmonicError> {
        cfg.validate()?;
        self.left.apply_config(&cfg);
        self.right.apply_config(&cfg);
        self.cfg = cfg;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn is_bypass(&self) -> bool {
        self.bypass
    }

    pub fn save_preset(
        &mut self,
        index: usize,
        cfg: SubharmonicConfig,
    ) -> Result<(), SubharmonicError> {
        self.presets.save(index, cfg)
    }

    pub fn recall_preset(&mut self, index: usize) -> Result<(), SubharmonicError> {
        let cfg = self.presets.load(index)?;
        self.set_config(cfg)
    }

    pub fn preset_bank(&self) -> &SubharmonicPresetBank {
        &self.presets
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.telemetry.reset();
    }

    pub fn meters(&self) -> MeterSnapshot {
        self.telemetry.snapshot()
    }

    pub fn reset_meters(&mut self) {
        self.telemetry.reset();
    }

    pub fn state_hash_u64(&self) -> u64 {
        let mut h = self.cfg.config_hash_u64();
        fnv_update_u64(&mut h, if self.bypass { 1 } else { 0 });
        fnv_update_u64(&mut h, self.telemetry.frames);
        fnv_update_u64(&mut h, self.telemetry.non_finite_hits);
        fnv_update_u64(&mut h, if self.left.divider.oct1_state { 1 } else { 0 });
        fnv_update_u64(&mut h, if self.left.divider.oct2_state { 1 } else { 0 });
        fnv_update_u64(&mut h, if self.right.divider.oct1_state { 1 } else { 0 });
        fnv_update_u64(&mut h, if self.right.divider.oct2_state { 1 } else { 0 });
        fnv_update_f64(&mut h, self.left.last_sub_wet);
        fnv_update_f64(&mut h, self.right.last_sub_wet);
        fnv_update_f64(&mut h, self.left.last_env);
        fnv_update_f64(&mut h, self.right.last_env);
        h
    }

    pub fn diagnostics(&self) -> ProcessorDiagnostics {
        ProcessorDiagnostics {
            bypass: self.bypass,
            sample_rate_hz: self.cfg.sample_rate_hz,
            left: ChannelDiagnostics {
                estimated_freq_hz: self.left.last_freq_hz,
                tracked_envelope: self.left.last_env,
                gate_open: self.left.last_gate_open,
                oct1_state: self.left.divider.oct1_state,
                oct2_state: self.left.divider.oct2_state,
                limiter_gr_db: self.left.limiter.last_gr_db,
                last_wet: self.left.last_sub_wet,
                last_dry: self.left.last_dry_sig,
            },
            right: ChannelDiagnostics {
                estimated_freq_hz: self.right.last_freq_hz,
                tracked_envelope: self.right.last_env,
                gate_open: self.right.last_gate_open,
                oct1_state: self.right.divider.oct1_state,
                oct2_state: self.right.divider.oct2_state,
                limiter_gr_db: self.right.limiter.last_gr_db,
                last_wet: self.right.last_sub_wet,
                last_dry: self.right.last_dry_sig,
            },
            state_hash: self.state_hash_u64(),
        }
    }

    #[inline]
    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let clean = sanitize_f64_counted(input as f64, &mut self.telemetry.non_finite_hits);
        if self.bypass {
            self.telemetry.record_frame(
                clean,
                clean,
                0.0,
                0.0,
                clean,
                clean,
                0.0,
                0.0,
                false,
                0.0,
                self.left.divider.oct1_state,
                self.left.divider.oct2_state,
            );
            return sanitize_f32(clean as f32);
        }
        let (dry, wet) = self
            .left
            .compute_sub_wet(clean, clean, self.cfg.sample_rate_hz);
        let out = self.left.finalize_mix(dry, wet);
        self.telemetry.record_frame(
            clean,
            clean,
            wet,
            wet,
            out,
            out,
            self.left.last_env,
            self.left.last_freq_hz,
            self.left.last_gate_open,
            self.left.limiter.last_gr_db,
            self.left.divider.oct1_state,
            self.left.divider.oct2_state,
        );
        sanitize_f32(out as f32)
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let clean_l = sanitize_f64_counted(in_l as f64, &mut self.telemetry.non_finite_hits);
        let clean_r = sanitize_f64_counted(in_r as f64, &mut self.telemetry.non_finite_hits);
        if self.bypass {
            self.telemetry.record_frame(
                clean_l,
                clean_r,
                0.0,
                0.0,
                clean_l,
                clean_r,
                0.0,
                0.0,
                false,
                0.0,
                self.left.divider.oct1_state,
                self.left.divider.oct2_state,
            );
            return (sanitize_f32(clean_l as f32), sanitize_f32(clean_r as f32));
        }
        let (det_l, det_r) = match self.cfg.stereo_link {
            StereoLinkMode::DualMono => (clean_l, clean_r),
            StereoLinkMode::LinkedPeak => {
                let dom = if abs_f64(clean_l) >= abs_f64(clean_r) {
                    clean_l
                } else {
                    clean_r
                };
                (dom, dom)
            }
            StereoLinkMode::MidSideSubMono | StereoLinkMode::SidePreservedDry => {
                let mid = 0.5 * (clean_l + clean_r);
                (mid, mid)
            }
        };
        let (dry_l, raw_wet_l) = self
            .left
            .compute_sub_wet(clean_l, det_l, self.cfg.sample_rate_hz);
        let (dry_r, raw_wet_r) =
            self.right
                .compute_sub_wet(clean_r, det_r, self.cfg.sample_rate_hz);

        let (wet_l, wet_r) = match self.cfg.stereo_link {
            StereoLinkMode::DualMono | StereoLinkMode::LinkedPeak => (raw_wet_l, raw_wet_r),
            StereoLinkMode::MidSideSubMono | StereoLinkMode::SidePreservedDry => {
                let mid = 0.5 * (raw_wet_l + raw_wet_r);
                let side = 0.5 * (raw_wet_l - raw_wet_r) * self.cfg.stereo_sub_mono_width;
                (mid + side, mid - side)
            }
        };

        let out_l = self.left.finalize_mix(dry_l, wet_l);
        let out_r = self.right.finalize_mix(dry_r, wet_r);
        let env_max = max_f64(self.left.last_env, self.right.last_env);
        let freq_avg = if self.left.last_freq_hz > 0.0 && self.right.last_freq_hz > 0.0 {
            0.5 * (self.left.last_freq_hz + self.right.last_freq_hz)
        } else {
            max_f64(self.left.last_freq_hz, self.right.last_freq_hz)
        };
        let gr_worst = min_f64(self.left.limiter.last_gr_db, self.right.limiter.last_gr_db);
        self.telemetry.record_frame(
            clean_l,
            clean_r,
            wet_l,
            wet_r,
            out_l,
            out_r,
            env_max,
            freq_avg,
            self.left.last_gate_open || self.right.last_gate_open,
            gr_worst,
            self.left.divider.oct1_state,
            self.left.divider.oct2_state,
        );
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SubharmonicError> {
        if input.len() != output.len() {
            return Err(SubharmonicError::BufferLengthMismatch);
        }
        if input.len() > MAX_STABLE_BLOCK {
            return Err(SubharmonicError::BlockSizeExceeded);
        }
        let mut idx = 0usize;
        while idx < input.len() {
            output[idx] = self.process_sample_mono(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), SubharmonicError> {
        if in_l.len() != in_r.len() || in_l.len() != out_l.len() || in_l.len() != out_r.len() {
            return Err(SubharmonicError::BufferLengthMismatch);
        }
        if in_l.len() > MAX_STABLE_BLOCK {
            return Err(SubharmonicError::BlockSizeExceeded);
        }
        let mut idx = 0usize;
        while idx < in_l.len() {
            let (yl, yr) = self.process_sample_stereo(in_l[idx], in_r[idx]);
            out_l[idx] = yl;
            out_r[idx] = yr;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SubharmonicError> {
        if input.len() != output.len() || (input.len() & 1) != 0 {
            return Err(SubharmonicError::BufferLengthMismatch);
        }
        let frames = input.len() / 2;
        if frames > MAX_STABLE_BLOCK {
            return Err(SubharmonicError::BlockSizeExceeded);
        }
        let mut idx = 0usize;
        while idx < frames {
            let pos = idx * 2;
            let (yl, yr) = self.process_sample_stereo(input[pos], input[pos + 1]);
            output[pos] = yl;
            output[pos + 1] = yr;
            idx += 1;
        }
        Ok(())
    }
}

pub fn estimate_zero_cross_freq_hz(samples: &[f32], sample_rate_hz: f64) -> f64 {
    if samples.len() < 4 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let mut crossings = 0usize;
    let mut prev = sanitize_f32(samples[0]);
    let mut idx = 1usize;
    while idx < samples.len() {
        let cur = sanitize_f32(samples[idx]);
        if prev <= 0.0 && cur > 0.0 {
            crossings = crossings.saturating_add(1);
        }
        prev = cur;
        idx += 1;
    }
    let duration_sec = (samples.len() as f64) / sample_rate_hz;
    if duration_sec <= MATH_EPS_F64 {
        0.0
    } else {
        (crossings as f64) / duration_sec
    }
}

pub fn compute_rms_f32(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let v = sanitize_f32(samples[idx]) as f64;
        sum_sq += v * v;
        idx += 1;
    }
    sqrt_approx_f64(sum_sq / (samples.len() as f64))
}

pub fn compute_peak_f32(samples: &[f32]) -> f64 {
    let mut peak = 0.0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let v = abs_f64(sanitize_f32(samples[idx]) as f64);
        if v > peak {
            peak = v;
        }
        idx += 1;
    }
    peak
}

pub fn compute_sub_band_energy_ratio(samples: &[f32], sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    if samples.is_empty() || !sample_rate_hz.is_finite() || sample_rate_hz < MATH_MIN_SR_HZ {
        return 0.0;
    }
    let mut xo = LinkwitzRileyCrossover::new(
        sample_rate_hz,
        clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.4),
        CrossoverSlope::FourthOrder24dB,
    );
    let mut lo_sq = 0.0;
    let mut total_sq = 0.0;
    let mut idx = 0usize;
    while idx < samples.len() {
        let x = sanitize_f32(samples[idx]) as f64;
        let (lo, _hi) = xo.split(x);
        lo_sq += lo * lo;
        total_sq += x * x;
        idx += 1;
    }
    if total_sq <= MATH_EPS_F64 {
        0.0
    } else {
        clamp_f64(lo_sq / total_sq, 0.0, 1.0)
    }
}

pub fn synth_sine_buffer(out: &mut [f32], freq_hz: f64, amp: f64, sample_rate_hz: f64) {
    if out.is_empty() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return;
    }
    let inc = MATH_TAU_F64 * freq_hz / sample_rate_hz;
    let mut phase = 0.0;
    let mut idx = 0usize;
    while idx < out.len() {
        out[idx] = sanitize_f32((sin_approx_f64(phase) * amp) as f32);
        phase = wrap_angle_rad(phase + inc);
        idx += 1;
    }
}

#[cfg(test)]
mod tests;
