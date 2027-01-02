#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = 0.5 * PI;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = 1.0 / LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_ALLOWED_FREQ_HZ: f64 = 20.0;
const MAX_ALLOWED_FREQ_HZ: f64 = 24_000.0;
const MAX_NOTCH_BANDS: usize = 16;
const SCAN_BINS: usize = 32;
const MAX_HISTORY_FRAMES: usize = 8;
const DENORMAL_GUARD: f64 = 1.0e-20;
const EPSILON: f64 = 1.0e-12;
const MIN_DB_FLOOR: f64 = -120.0;
const MAX_DB_CEIL: f64 = 24.0;
const DETECTION_INTERVAL_SAMPLES: usize = 32;
const DEFAULT_HOLD_FRAMES: usize = 12;
const DEFAULT_MISS_DEATH_FRAMES: usize = 24;
const MAX_COEFF_SAFE_MAG: f64 = 1.0e6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResonanceSuppressorError {
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidBandCount,
    InvalidFrequencyRange,
    InvalidThreshold,
    InvalidDepth,
    InvalidQFactor,
    InvalidAttackRelease,
    InvalidSensitivity,
    InvalidSoftKnee,
    InvalidMix,
    InvalidOutputTrim,
    InvalidSmoothing,
    InvalidSpectralTilt,
    InvalidHysteresis,
    InvalidBandIndex,
    InvalidPresetId,
    BufferLengthMismatch,
    NonFiniteInput,
    InvalidPinnedFrequency,
    InvalidSharpness,
    InvalidChannelCount,
}

impl ResonanceSuppressorError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidBlockSize => "处理块大小必须为正偶数或有效非零长度",
            Self::InvalidBandCount => "谐振陷波频段数量必须在 1 到 16 之间",
            Self::InvalidFrequencyRange => "检测频段上下限无效或超出奈奎斯特频率",
            Self::InvalidThreshold => "谐振检测阈值必须在 -60 dB 到 0 dB 之间",
            Self::InvalidDepth => "最大衰减深度必须在 0 dB 到 36 dB 之间",
            Self::InvalidQFactor => "陷波品质因数范围无效",
            Self::InvalidAttackRelease => "起音或释放时间参数无效",
            Self::InvalidSensitivity => "谐振灵敏度必须在 0.0 到 1.0 之间",
            Self::InvalidSoftKnee => "软拐点宽度必须在 0 dB 到 24 dB 之间",
            Self::InvalidMix => "干湿混合比例必须在 0.0 到 1.0 之间",
            Self::InvalidOutputTrim => "输出增益补偿必须在 -24 dB 到 24 dB 之间",
            Self::InvalidSmoothing => "频率平滑时间常数无效",
            Self::InvalidSpectralTilt => "频谱倾斜补偿斜率必须在 -12 dB 到 12 dB 之间",
            Self::InvalidHysteresis => "追踪迟滞窗口必须在 0 dB 到 12 dB 之间",
            Self::InvalidBandIndex => "陷波频段索引超出有效范围",
            Self::InvalidPresetId => "预设编号超出有效范围",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不匹配",
            Self::NonFiniteInput => "输入参数包含非有限数值",
            Self::InvalidPinnedFrequency => "手动锁定频点超出有效频率范围",
            Self::InvalidSharpness => "窄带锐度参数必须在 0.0 到 1.0 之间",
            Self::InvalidChannelCount => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for ResonanceSuppressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoMode {
    StereoLinked,
    DualMono,
    MidOnly,
    SideOnly,
    MidSideIndependent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenMode {
    Processed,
    Delta,
    Bypass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorWeighting {
    Flat,
    PresenceBell,
    DeHarshIso,
    SibilanceFocus,
    TiltCompensated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingMode {
    Adaptive,
    HarmonicLock,
    Stationary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    PeakingNotch,
    PureNotch,
    DynamicBell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressorPreset {
    VocalDeHarsh,
    CymbalTamer,
    MasterPolish,
    AcousticGuitar,
    SynthLead,
    BroadcastVoice,
}

impl SuppressorPreset {
    pub fn from_index(index: usize) -> Result<Self, ResonanceSuppressorError> {
        match index {
            0 => Ok(Self::VocalDeHarsh),
            1 => Ok(Self::CymbalTamer),
            2 => Ok(Self::MasterPolish),
            3 => Ok(Self::AcousticGuitar),
            4 => Ok(Self::SynthLead),
            5 => Ok(Self::BroadcastVoice),
            _ => Err(ResonanceSuppressorError::InvalidPresetId),
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::VocalDeHarsh => "人声刺耳抑制",
            Self::CymbalTamer => "镲片高频驯服",
            Self::MasterPolish => "母带谐振抛光",
            Self::AcousticGuitar => "木吉他毛刺消除",
            Self::SynthLead => "合成器主音柔化",
            Self::BroadcastVoice => "播音齿音控制",
        }
    }
}

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        clamp_f64(value, -MAX_COEFF_SAFE_MAG, MAX_COEFF_SAFE_MAG)
    }
}

#[inline]
fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || (value < 1.0e-18 && value > -1.0e-18) {
        0.0
    } else {
        clamp_f32(value, -16.0, 16.0)
    }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let i = value as i64;
    let f = i as f64;
    if f > value { f - 1.0 } else { f }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut x = if value > 1.0 { value } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (x + value / x);
        if abs_f64(next - x) <= 1.0e-15 * abs_f64(next) {
            return next;
        }
        x = next;
        i += 1;
    }
    x
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(value, -80.0, 80.0);
    let k = (clamped / LN_2) as i32;
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    let mut scale = 1.0;
    let steps = if k >= 0 { k } else { -k };
    let mut s = 0;
    while s < steps {
        scale *= 2.0;
        s += 1;
    }
    if k >= 0 { sum * scale } else { sum / scale }
}

fn ln_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return MIN_DB_FLOOR * LN_10 * 0.05;
    }
    let mut v = value;
    let mut exp2 = 0i32;
    while v > 1.4142135623730951 {
        v *= 0.5;
        exp2 += 1;
    }
    while v < 0.7071067811865476 {
        v *= 2.0;
        exp2 -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 19 {
        sum += pow_t / (n as f64);
        pow_t *= t2;
        if abs_f64(pow_t) < 1.0e-15 {
            break;
        }
        n += 2;
    }
    2.0 * sum + (exp2 as f64) * LN_2
}

#[inline]
fn log10_f64(value: f64) -> f64 {
    ln_f64(value) * INV_LN_10
}

#[inline]
fn pow10_f64(value: f64) -> f64 {
    exp_f64(value * LN_10)
}

#[inline]
fn pow_f64(base: f64, exponent: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    exp_f64(exponent * ln_f64(base))
}

fn wrap_angle_pi(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let k = floor_f64((angle + PI) / TWO_PI);
    angle - k * TWO_PI
}

fn sin_f64(angle: f64) -> f64 {
    let mut x = wrap_angle_pi(angle);
    if x > HALF_PI {
        x = PI - x;
    } else if x < -HALF_PI {
        x = -PI - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 11 {
        term *= -x2 / (((2 * n) * (2 * n + 1)) as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    sum
}

#[inline]
fn cos_f64(angle: f64) -> f64 {
    sin_f64(angle + HALF_PI)
}

fn db_to_linear_f64(db: f64) -> f64 {
    pow10_f64(clamp_f64(db, MIN_DB_FLOOR, MAX_DB_CEIL) * 0.05)
}

fn linear_to_db_f64(linear: f64) -> f64 {
    let v = abs_f64(linear);
    if v < 1.0e-6 {
        MIN_DB_FLOOR
    } else {
        clamp_f64(20.0 * log10_f64(v), MIN_DB_FLOOR, MAX_DB_CEIL)
    }
}

#[inline]
fn one_pole_coeff_from_ms(time_ms: f64, sample_rate: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate;
    exp_f64(-1.0 / samples)
}

#[inline]
fn log_lerp(lo: f64, hi: f64, t: f64) -> f64 {
    let tc = clamp_f64(t, 0.0, 1.0);
    lo * pow_f64(hi / lo, tc)
}

#[inline]
fn ms_encode(left: f64, right: f64) -> (f64, f64) {
    ((left + right) * INV_SQRT_2, (left - right) * INV_SQRT_2)
}

#[inline]
fn ms_decode(mid: f64, side: f64) -> (f64, f64) {
    ((mid + side) * INV_SQRT_2, (mid - side) * INV_SQRT_2)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SuppressorConfig {
    pub sample_rate: f64,
    pub max_bands: usize,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub threshold_db: f32,
    pub max_depth_db: f32,
    pub min_q: f32,
    pub max_q: f32,
    pub sharpness: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sensitivity: f32,
    pub soft_knee_db: f32,
    pub stereo_mode: StereoMode,
    pub listen_mode: ListenMode,
    pub weighting: DetectorWeighting,
    pub tracking_mode: TrackingMode,
    pub topology: FilterTopology,
    pub spectral_tilt_db_per_oct: f32,
    pub hysteresis_db: f32,
    pub freq_smooth_ms: f32,
    pub wet_mix: f32,
    pub output_trim_db: f32,
    pub harmonic_guard: bool,
}

impl Default for SuppressorConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            max_bands: 6,
            min_freq_hz: 1_200.0,
            max_freq_hz: 12_000.0,
            threshold_db: -24.0,
            max_depth_db: 12.0,
            min_q: 4.0,
            max_q: 24.0,
            sharpness: 0.65,
            attack_ms: 4.0,
            release_ms: 85.0,
            sensitivity: 0.6,
            soft_knee_db: 6.0,
            stereo_mode: StereoMode::StereoLinked,
            listen_mode: ListenMode::Processed,
            weighting: DetectorWeighting::DeHarshIso,
            tracking_mode: TrackingMode::Adaptive,
            topology: FilterTopology::PeakingNotch,
            spectral_tilt_db_per_oct: 1.5,
            hysteresis_db: 2.0,
            freq_smooth_ms: 18.0,
            wet_mix: 1.0,
            output_trim_db: 0.0,
            harmonic_guard: true,
        }
    }
}

impl SuppressorConfig {
    pub fn new(sample_rate: f64) -> Result<Self, ResonanceSuppressorError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(ResonanceSuppressorError::InvalidSampleRate);
        }
        let mut cfg = Self {
            sample_rate,
            ..Self::default()
        };
        let nyquist = sample_rate * 0.45;
        if cfg.max_freq_hz > nyquist {
            cfg.max_freq_hz = nyquist;
        }
        if cfg.min_freq_hz >= cfg.max_freq_hz * 0.85 {
            cfg.min_freq_hz = clamp_f64(cfg.max_freq_hz * 0.2, MIN_ALLOWED_FREQ_HZ, nyquist * 0.5);
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_preset(
        sample_rate: f64,
        preset: SuppressorPreset,
    ) -> Result<Self, ResonanceSuppressorError> {
        let mut cfg = Self::new(sample_rate)?;
        match preset {
            SuppressorPreset::VocalDeHarsh => {
                cfg.max_bands = 6;
                cfg.min_freq_hz = 1_800.0;
                cfg.max_freq_hz = 9_500.0;
                cfg.threshold_db = -26.0;
                cfg.max_depth_db = 10.0;
                cfg.min_q = 5.0;
                cfg.max_q = 22.0;
                cfg.sharpness = 0.7;
                cfg.attack_ms = 3.0;
                cfg.release_ms = 70.0;
                cfg.sensitivity = 0.65;
                cfg.weighting = DetectorWeighting::DeHarshIso;
                cfg.stereo_mode = StereoMode::StereoLinked;
            }
            SuppressorPreset::CymbalTamer => {
                cfg.max_bands = 8;
                cfg.min_freq_hz = 3_200.0;
                cfg.max_freq_hz = 16_000.0;
                cfg.threshold_db = -22.0;
                cfg.max_depth_db = 14.0;
                cfg.min_q = 6.0;
                cfg.max_q = 28.0;
                cfg.sharpness = 0.8;
                cfg.attack_ms = 1.5;
                cfg.release_ms = 55.0;
                cfg.sensitivity = 0.75;
                cfg.weighting = DetectorWeighting::SibilanceFocus;
                cfg.stereo_mode = StereoMode::StereoLinked;
            }
            SuppressorPreset::MasterPolish => {
                cfg.max_bands = 5;
                cfg.min_freq_hz = 1_000.0;
                cfg.max_freq_hz = 14_000.0;
                cfg.threshold_db = -20.0;
                cfg.max_depth_db = 6.0;
                cfg.min_q = 4.5;
                cfg.max_q = 18.0;
                cfg.sharpness = 0.55;
                cfg.attack_ms = 6.0;
                cfg.release_ms = 120.0;
                cfg.sensitivity = 0.45;
                cfg.weighting = DetectorWeighting::TiltCompensated;
                cfg.stereo_mode = StereoMode::MidSideIndependent;
            }
            SuppressorPreset::AcousticGuitar => {
                cfg.max_bands = 6;
                cfg.min_freq_hz = 900.0;
                cfg.max_freq_hz = 8_500.0;
                cfg.threshold_db = -25.0;
                cfg.max_depth_db = 11.0;
                cfg.min_q = 4.0;
                cfg.max_q = 20.0;
                cfg.sharpness = 0.6;
                cfg.attack_ms = 3.5;
                cfg.release_ms = 90.0;
                cfg.sensitivity = 0.6;
                cfg.weighting = DetectorWeighting::PresenceBell;
                cfg.tracking_mode = TrackingMode::HarmonicLock;
            }
            SuppressorPreset::SynthLead => {
                cfg.max_bands = 8;
                cfg.min_freq_hz = 1_500.0;
                cfg.max_freq_hz = 12_500.0;
                cfg.threshold_db = -24.0;
                cfg.max_depth_db = 15.0;
                cfg.min_q = 7.0;
                cfg.max_q = 30.0;
                cfg.sharpness = 0.82;
                cfg.attack_ms = 2.0;
                cfg.release_ms = 65.0;
                cfg.sensitivity = 0.72;
                cfg.weighting = DetectorWeighting::Flat;
                cfg.tracking_mode = TrackingMode::Adaptive;
            }
            SuppressorPreset::BroadcastVoice => {
                cfg.max_bands = 4;
                cfg.min_freq_hz = 2_400.0;
                cfg.max_freq_hz = 10_000.0;
                cfg.threshold_db = -28.0;
                cfg.max_depth_db = 12.0;
                cfg.min_q = 5.0;
                cfg.max_q = 18.0;
                cfg.sharpness = 0.62;
                cfg.attack_ms = 2.0;
                cfg.release_ms = 60.0;
                cfg.sensitivity = 0.7;
                cfg.weighting = DetectorWeighting::SibilanceFocus;
                cfg.stereo_mode = StereoMode::MidOnly;
            }
        }
        let nyquist = cfg.sample_rate * 0.45;
        if cfg.max_freq_hz > nyquist {
            cfg.max_freq_hz = nyquist;
        }
        if cfg.min_freq_hz >= cfg.max_freq_hz * 0.85 {
            cfg.min_freq_hz = clamp_f64(cfg.max_freq_hz * 0.2, MIN_ALLOWED_FREQ_HZ, nyquist * 0.5);
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ResonanceSuppressorError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(ResonanceSuppressorError::InvalidSampleRate);
        }
        if self.max_bands == 0 || self.max_bands > MAX_NOTCH_BANDS {
            return Err(ResonanceSuppressorError::InvalidBandCount);
        }
        let nyquist = self.sample_rate * 0.48;
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < MIN_ALLOWED_FREQ_HZ
            || self.max_freq_hz > MAX_ALLOWED_FREQ_HZ
            || self.max_freq_hz > nyquist
            || self.min_freq_hz >= self.max_freq_hz
        {
            return Err(ResonanceSuppressorError::InvalidFrequencyRange);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(ResonanceSuppressorError::InvalidThreshold);
        }
        if !self.max_depth_db.is_finite() || self.max_depth_db < 0.0 || self.max_depth_db > 36.0 {
            return Err(ResonanceSuppressorError::InvalidDepth);
        }
        if !self.min_q.is_finite()
            || !self.max_q.is_finite()
            || self.min_q < 0.5
            || self.max_q > 60.0
            || self.min_q > self.max_q
        {
            return Err(ResonanceSuppressorError::InvalidQFactor);
        }
        if !self.sharpness.is_finite() || self.sharpness < 0.0 || self.sharpness > 1.0 {
            return Err(ResonanceSuppressorError::InvalidSharpness);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < 0.1
            || self.attack_ms > 200.0
            || self.release_ms < 5.0
            || self.release_ms > 2000.0
        {
            return Err(ResonanceSuppressorError::InvalidAttackRelease);
        }
        if !self.sensitivity.is_finite() || self.sensitivity < 0.0 || self.sensitivity > 1.0 {
            return Err(ResonanceSuppressorError::InvalidSensitivity);
        }
        if !self.soft_knee_db.is_finite() || self.soft_knee_db < 0.0 || self.soft_knee_db > 24.0 {
            return Err(ResonanceSuppressorError::InvalidSoftKnee);
        }
        if !self.spectral_tilt_db_per_oct.is_finite()
            || self.spectral_tilt_db_per_oct < -12.0
            || self.spectral_tilt_db_per_oct > 12.0
        {
            return Err(ResonanceSuppressorError::InvalidSpectralTilt);
        }
        if !self.hysteresis_db.is_finite() || self.hysteresis_db < 0.0 || self.hysteresis_db > 12.0
        {
            return Err(ResonanceSuppressorError::InvalidHysteresis);
        }
        if !self.freq_smooth_ms.is_finite()
            || self.freq_smooth_ms < 0.5
            || self.freq_smooth_ms > 500.0
        {
            return Err(ResonanceSuppressorError::InvalidSmoothing);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ResonanceSuppressorError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 24.0
        {
            return Err(ResonanceSuppressorError::InvalidOutputTrim);
        }
        Ok(())
    }

    pub fn with_max_bands(mut self, max_bands: usize) -> Self {
        self.max_bands = max_bands;
        self
    }

    pub fn with_freq_range(mut self, min_freq_hz: f64, max_freq_hz: f64) -> Self {
        self.min_freq_hz = min_freq_hz;
        self.max_freq_hz = max_freq_hz;
        self
    }

    pub fn with_threshold_db(mut self, threshold_db: f32) -> Self {
        self.threshold_db = threshold_db;
        self
    }

    pub fn with_max_depth_db(mut self, max_depth_db: f32) -> Self {
        self.max_depth_db = max_depth_db;
        self
    }

    pub fn with_q_range(mut self, min_q: f32, max_q: f32) -> Self {
        self.min_q = min_q;
        self.max_q = max_q;
        self
    }

    pub fn with_stereo_mode(mut self, stereo_mode: StereoMode) -> Self {
        self.stereo_mode = stereo_mode;
        self
    }

    pub fn with_listen_mode(mut self, listen_mode: ListenMode) -> Self {
        self.listen_mode = listen_mode;
        self
    }

    pub fn with_weighting(mut self, weighting: DetectorWeighting) -> Self {
        self.weighting = weighting;
        self
    }

    pub fn with_tracking_mode(mut self, tracking_mode: TrackingMode) -> Self {
        self.tracking_mode = tracking_mode;
        self
    }

    pub fn with_topology(mut self, topology: FilterTopology) -> Self {
        self.topology = topology;
        self
    }

    pub fn with_wet_mix(mut self, wet_mix: f32) -> Self {
        self.wet_mix = wet_mix;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn peaking_eq(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::identity();
        }
        let f = clamp_f64(freq_hz, MIN_ALLOWED_FREQ_HZ, sample_rate * 0.48);
        let q_safe = clamp_f64(q, 0.25, 80.0);
        let a = pow10_f64(clamp_f64(gain_db, -48.0, 24.0) / 40.0);
        let w0 = TWO_PI * f / sample_rate;
        let sin_w = sin_f64(w0);
        let cos_w = cos_f64(w0);
        let alpha = sin_w / (2.0 * q_safe);
        let a0 = 1.0 + alpha / a;
        if abs_f64(a0) < EPSILON {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }

    pub fn notch(sample_rate: f64, freq_hz: f64, q: f64, blend: f64) -> Self {
        let m = clamp_f64(blend, 0.0, 1.0);
        if m <= 1.0e-5 {
            return Self::identity();
        }
        let f = clamp_f64(freq_hz, MIN_ALLOWED_FREQ_HZ, sample_rate * 0.48);
        let q_safe = clamp_f64(q, 0.25, 80.0);
        let w0 = TWO_PI * f / sample_rate;
        let sin_w = sin_f64(w0);
        let cos_w = cos_f64(w0);
        let alpha = sin_w / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        if abs_f64(a0) < EPSILON {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        let nb0 = inv_a0;
        let nb1 = -2.0 * cos_w * inv_a0;
        let nb2 = inv_a0;
        let na1 = -2.0 * cos_w * inv_a0;
        let na2 = (1.0 - alpha) * inv_a0;
        Self {
            b0: (1.0 - m) + m * nb0,
            b1: m * nb1,
            b2: m * nb2,
            a1: m * na1,
            a2: m * na2,
        }
    }

    pub fn bandpass_constant_peak(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let f = clamp_f64(freq_hz, MIN_ALLOWED_FREQ_HZ, sample_rate * 0.48);
        let q_safe = clamp_f64(q, 0.5, 60.0);
        let w0 = TWO_PI * f / sample_rate;
        let sin_w = sin_f64(w0);
        let cos_w = cos_f64(w0);
        let alpha = sin_w / (2.0 * q_safe);
        let a0 = 1.0 + alpha;
        if abs_f64(a0) < EPSILON {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn is_stable(&self) -> bool {
        if !self.b0.is_finite()
            || !self.b1.is_finite()
            || !self.b2.is_finite()
            || !self.a1.is_finite()
            || !self.a2.is_finite()
        {
            return false;
        }
        abs_f64(self.a2) < 1.0 && abs_f64(self.a1) < (1.0 + self.a2)
    }

    pub fn magnitude_response_linear(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        let f = clamp_f64(freq_hz, 1.0, sample_rate * 0.499);
        let w = TWO_PI * f / sample_rate;
        let cos_w = cos_f64(w);
        let sin_w = sin_f64(w);
        let cos_2w = cos_w * cos_w - sin_w * sin_w;
        let sin_2w = 2.0 * sin_w * cos_w;
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;
        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq < EPSILON {
            return 1.0;
        }
        sqrt_f64(num_mag_sq / den_mag_sq)
    }

    pub fn magnitude_response_db(&self, sample_rate: f64, freq_hz: f64) -> f64 {
        linear_to_db_f64(self.magnitude_response_linear(sample_rate, freq_hz))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let x = sanitize_f64(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = sanitize_f64(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = sanitize_f64(coeffs.b2 * x - coeffs.a2 * y);
        sanitize_f64(y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: one_pole_coeff_from_ms(time_ms, sample_rate),
        }
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate: f64) {
        self.coeff = one_pole_coeff_from_ms(time_ms, sample_rate);
    }

    fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    fn snap(&mut self, value: f64) {
        if value.is_finite() {
            self.current = value;
            self.target = value;
        }
    }

    #[inline]
    fn tick(&mut self) -> f64 {
        self.current = sanitize_f64(self.target + self.coeff * (self.current - self.target));
        self.current
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BallisticEnvelope {
    env_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl BallisticEnvelope {
    fn new(attack_ms: f64, release_ms: f64, sample_rate: f64) -> Self {
        Self {
            env_db: 0.0,
            attack_coeff: one_pole_coeff_from_ms(attack_ms, sample_rate),
            release_coeff: one_pole_coeff_from_ms(release_ms, sample_rate),
        }
    }

    fn update_times(&mut self, attack_ms: f64, release_ms: f64, sample_rate: f64) {
        self.attack_coeff = one_pole_coeff_from_ms(attack_ms, sample_rate);
        self.release_coeff = one_pole_coeff_from_ms(release_ms, sample_rate);
    }

    fn reset(&mut self) {
        self.env_db = 0.0;
    }

    #[inline]
    fn tick(&mut self, target_reduction_db: f64) -> f64 {
        let tgt = clamp_f64(target_reduction_db, 0.0, 36.0);
        let coeff = if tgt > self.env_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_db = sanitize_f64(tgt + coeff * (self.env_db - tgt));
        self.env_db
    }
}

fn compute_soft_knee_reduction(
    prominence_db: f64,
    threshold_db: f64,
    knee_db: f64,
    max_depth_db: f64,
    sensitivity: f64,
) -> f64 {
    let slope = clamp_f64(0.35 + 1.45 * sensitivity, 0.1, 2.5);
    let over = prominence_db - threshold_db;
    let raw = if knee_db <= 1.0e-4 {
        if over <= 0.0 { 0.0 } else { over * slope }
    } else {
        let half_knee = 0.5 * knee_db;
        if over <= -half_knee {
            0.0
        } else if over >= half_knee {
            over * slope
        } else {
            let x = over + half_knee;
            (x * x / (2.0 * knee_db)) * slope
        }
    };
    clamp_f64(raw, 0.0, max_depth_db)
}

fn weighting_offset_db(freq_hz: f64, weighting: DetectorWeighting, tilt_db_per_oct: f64) -> f64 {
    let f = clamp_f64(freq_hz, MIN_ALLOWED_FREQ_HZ, MAX_ALLOWED_FREQ_HZ);
    let oct_from_1k = ln_f64(f / 1_000.0) / LN_2;
    match weighting {
        DetectorWeighting::Flat => 0.0,
        DetectorWeighting::PresenceBell => {
            let d = (ln_f64(f / 3_500.0) / LN_2) / 1.1;
            3.5 * exp_f64(-d * d)
        }
        DetectorWeighting::DeHarshIso => {
            let d_low = (ln_f64(f / 2_800.0) / LN_2) / 0.85;
            let d_high = (ln_f64(f / 6_200.0) / LN_2) / 0.9;
            4.0 * exp_f64(-d_low * d_low) + 2.8 * exp_f64(-d_high * d_high)
        }
        DetectorWeighting::SibilanceFocus => {
            let d = (ln_f64(f / 6_800.0) / LN_2) / 0.75;
            5.0 * exp_f64(-d * d)
        }
        DetectorWeighting::TiltCompensated => clamp_f64(oct_from_1k * tilt_db_per_oct, -12.0, 12.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ScanBin {
    freq_hz: f64,
    q: f64,
    coeffs: BiquadCoeffs,
    state_l: BiquadState,
    state_r: BiquadState,
    power_avg: f64,
    weight_db: f64,
    energy_db: f64,
}

impl ScanBin {
    fn new(
        sample_rate: f64,
        freq_hz: f64,
        q: f64,
        weighting: DetectorWeighting,
        tilt_db_per_oct: f64,
    ) -> Self {
        Self {
            freq_hz,
            q,
            coeffs: BiquadCoeffs::bandpass_constant_peak(sample_rate, freq_hz, q),
            state_l: BiquadState::default(),
            state_r: BiquadState::default(),
            power_avg: 0.0,
            weight_db: weighting_offset_db(freq_hz, weighting, tilt_db_per_oct),
            energy_db: MIN_DB_FLOOR,
        }
    }

    fn reset(&mut self) {
        self.state_l.reset();
        self.state_r.reset();
        self.power_avg = 0.0;
        self.energy_db = MIN_DB_FLOOR;
    }

    #[inline]
    fn feed(&mut self, left: f64, right: f64, linked: bool, coeff: f64) {
        let yl = self.state_l.process(left, &self.coeffs);
        let p = if linked {
            let yr = self.state_r.process(right, &self.coeffs);
            0.5 * (yl * yl + yr * yr)
        } else {
            yl * yl
        };
        self.power_avg = sanitize_f64(p + coeff * (self.power_avg - p));
    }

    #[inline]
    fn refresh_energy_db(&mut self) {
        let rms = sqrt_f64(self.power_avg);
        self.energy_db = linear_to_db_f64(rms) + self.weight_db;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResonancePeak {
    pub bin_index: usize,
    pub freq_hz: f64,
    pub energy_db: f64,
    pub baseline_db: f64,
    pub prominence_db: f64,
    pub suggested_q: f64,
    pub sharpness_ratio: f64,
}

impl Default for ResonancePeak {
    fn default() -> Self {
        Self {
            bin_index: 0,
            freq_hz: 1_000.0,
            energy_db: MIN_DB_FLOOR,
            baseline_db: MIN_DB_FLOOR,
            prominence_db: 0.0,
            suggested_q: 8.0,
            sharpness_ratio: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BandpassScannerBank {
    bins: [ScanBin; SCAN_BINS],
    baseline_db: [f64; SCAN_BINS],
    history_crest: [f64; MAX_HISTORY_FRAMES],
    history_cursor: usize,
    energy_smooth_coeff: f64,
}

impl BandpassScannerBank {
    fn new(config: &SuppressorConfig) -> Self {
        let default_bin = ScanBin::new(
            config.sample_rate,
            1_000.0,
            8.0,
            config.weighting,
            config.spectral_tilt_db_per_oct as f64,
        );
        let mut bank = Self {
            bins: [default_bin; SCAN_BINS],
            baseline_db: [MIN_DB_FLOOR; SCAN_BINS],
            history_crest: [0.0; MAX_HISTORY_FRAMES],
            history_cursor: 0,
            energy_smooth_coeff: one_pole_coeff_from_ms(12.0, config.sample_rate),
        };
        bank.rebuild(config);
        bank
    }

    fn rebuild(&mut self, config: &SuppressorConfig) {
        let lo = config.min_freq_hz;
        let hi = config.max_freq_hz;
        let base_q = 4.0 + (config.sharpness as f64) * 10.0;
        let mut i = 0;
        while i < SCAN_BINS {
            let t = (i as f64) / ((SCAN_BINS - 1) as f64);
            let f = log_lerp(lo, hi, t);
            self.bins[i] = ScanBin::new(
                config.sample_rate,
                f,
                base_q,
                config.weighting,
                config.spectral_tilt_db_per_oct as f64,
            );
            self.baseline_db[i] = MIN_DB_FLOOR;
            i += 1;
        }
        self.energy_smooth_coeff = one_pole_coeff_from_ms(10.0, config.sample_rate);
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < SCAN_BINS {
            self.bins[i].reset();
            self.baseline_db[i] = MIN_DB_FLOOR;
            i += 1;
        }
        self.history_crest = [0.0; MAX_HISTORY_FRAMES];
        self.history_cursor = 0;
    }

    #[inline]
    fn feed_stereo(&mut self, left: f64, right: f64, linked: bool) {
        let c = self.energy_smooth_coeff;
        let mut i = 0;
        while i < SCAN_BINS {
            self.bins[i].feed(left, right, linked, c);
            i += 1;
        }
    }

    fn detect_peaks(
        &mut self,
        config: &SuppressorConfig,
        out_peaks: &mut [ResonancePeak; MAX_NOTCH_BANDS],
    ) -> (usize, f64) {
        let mut i = 0;
        let mut max_e = MIN_DB_FLOOR;
        let mut sum_e = 0.0;
        while i < SCAN_BINS {
            self.bins[i].refresh_energy_db();
            let e = self.bins[i].energy_db;
            if e > max_e {
                max_e = e;
            }
            sum_e += e;
            i += 1;
        }
        let global_mean = sum_e / (SCAN_BINS as f64);
        let crest = clamp_f64(max_e - global_mean, 0.0, 60.0);
        self.history_crest[self.history_cursor] = crest;
        self.history_cursor = (self.history_cursor + 1) % MAX_HISTORY_FRAMES;

        let mut i2 = 0;
        while i2 < SCAN_BINS {
            let start = i2.saturating_sub(3);
            let end = if i2 + 3 < SCAN_BINS {
                i2 + 3
            } else {
                SCAN_BINS - 1
            };
            let mut local_sum = 0.0;
            let mut local_count = 0usize;
            let mut j = start;
            while j <= end {
                if j != i2 {
                    local_sum += self.bins[j].energy_db;
                    local_count += 1;
                }
                j += 1;
            }
            let local_mean = if local_count > 0 {
                local_sum / (local_count as f64)
            } else {
                self.bins[i2].energy_db
            };
            self.baseline_db[i2] = 0.7 * local_mean + 0.3 * global_mean;
            i2 += 1;
        }

        let mut candidates = [ResonancePeak::default(); SCAN_BINS];
        let mut cand_count = 0usize;
        let min_abs_db = config.threshold_db as f64;
        let min_prominence = 1.2 + (1.0 - config.sensitivity as f64) * 3.8;
        let mut k = 0;
        while k < SCAN_BINS {
            let e = self.bins[k].energy_db;
            if e >= min_abs_db {
                let left_e = if k > 0 {
                    self.bins[k - 1].energy_db
                } else {
                    e - 0.1
                };
                let right_e = if k + 1 < SCAN_BINS {
                    self.bins[k + 1].energy_db
                } else {
                    e - 0.1
                };
                if e >= left_e && e >= right_e {
                    let base = self.baseline_db[k];
                    let prom = e - base;
                    if prom >= min_prominence {
                        let neighbor_avg = 0.5 * (left_e + right_e);
                        let sharp_drop = clamp_f64((e - neighbor_avg) / 12.0, 0.0, 1.0);
                        let q_norm = clamp_f64(
                            0.35 * (config.sharpness as f64) + 0.65 * sharp_drop,
                            0.0,
                            1.0,
                        );
                        let suggested_q = config.min_q as f64
                            + q_norm * (config.max_q as f64 - config.min_q as f64);
                        let freq_refined = self.refine_peak_frequency(k, left_e, e, right_e);
                        candidates[cand_count] = ResonancePeak {
                            bin_index: k,
                            freq_hz: clamp_f64(
                                freq_refined,
                                config.min_freq_hz,
                                config.max_freq_hz,
                            ),
                            energy_db: e,
                            baseline_db: base,
                            prominence_db: prom,
                            suggested_q,
                            sharpness_ratio: sharp_drop,
                        };
                        cand_count += 1;
                    }
                }
            }
            k += 1;
        }

        let mut a = 0;
        while a < cand_count {
            let mut b = a + 1;
            while b < cand_count {
                if candidates[b].prominence_db > candidates[a].prominence_db {
                    let tmp = candidates[a];
                    candidates[a] = candidates[b];
                    candidates[b] = tmp;
                }
                b += 1;
            }
            a += 1;
        }

        let limit = if config.max_bands < MAX_NOTCH_BANDS {
            config.max_bands
        } else {
            MAX_NOTCH_BANDS
        };
        let mut selected = 0usize;
        let mut c_idx = 0usize;
        while c_idx < cand_count && selected < limit {
            let cand = candidates[c_idx];
            let mut too_close = false;
            let mut s_idx = 0usize;
            while s_idx < selected {
                let ratio = cand.freq_hz / out_peaks[s_idx].freq_hz;
                let oct_dist = abs_f64(ln_f64(ratio) / LN_2);
                if oct_dist < 0.14 {
                    too_close = true;
                    break;
                }
                s_idx += 1;
            }
            if !too_close {
                out_peaks[selected] = cand;
                selected += 1;
            }
            c_idx += 1;
        }

        let mut crest_avg = 0.0;
        let mut h = 0;
        while h < MAX_HISTORY_FRAMES {
            crest_avg += self.history_crest[h];
            h += 1;
        }
        (selected, crest_avg / (MAX_HISTORY_FRAMES as f64))
    }

    fn refine_peak_frequency(
        &self,
        idx: usize,
        left_db: f64,
        center_db: f64,
        right_db: f64,
    ) -> f64 {
        let f_c = self.bins[idx].freq_hz;
        if idx == 0 || idx + 1 >= SCAN_BINS {
            return f_c;
        }
        let denom = left_db - 2.0 * center_db + right_db;
        if abs_f64(denom) < 1.0e-5 {
            return f_c;
        }
        let offset = clamp_f64(0.5 * (left_db - right_db) / denom, -0.45, 0.45);
        if offset >= 0.0 {
            log_lerp(f_c, self.bins[idx + 1].freq_hz, offset)
        } else {
            log_lerp(f_c, self.bins[idx - 1].freq_hz, -offset)
        }
    }

    fn snapshot_energies(&self) -> [f32; SCAN_BINS] {
        let mut out = [MIN_DB_FLOOR as f32; SCAN_BINS];
        let mut i = 0;
        while i < SCAN_BINS {
            out[i] = self.bins[i].energy_db as f32;
            i += 1;
        }
        out
    }

    fn snapshot_baselines(&self) -> [f32; SCAN_BINS] {
        let mut out = [MIN_DB_FLOOR as f32; SCAN_BINS];
        let mut i = 0;
        while i < SCAN_BINS {
            out[i] = self.baseline_db[i] as f32;
            i += 1;
        }
        out
    }

    fn snapshot_freqs(&self) -> [f32; SCAN_BINS] {
        let mut out = [0.0f32; SCAN_BINS];
        let mut i = 0;
        while i < SCAN_BINS {
            out[i] = self.bins[i].freq_hz as f32;
            i += 1;
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnitudeSpectrumSnapshot {
    pub frequencies_hz: [f32; SCAN_BINS],
    pub energies_db: [f32; SCAN_BINS],
    pub baselines_db: [f32; SCAN_BINS],
    pub crest_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandTelemetry {
    pub index: usize,
    pub active: bool,
    pub pinned: bool,
    pub freq_hz: f32,
    pub q: f32,
    pub reduction_db: f32,
    pub prominence_db: f32,
    pub age_frames: u32,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            index: 0,
            active: false,
            pinned: false,
            freq_hz: 1_000.0,
            q: 8.0,
            reduction_db: 0.0,
            prominence_db: 0.0,
            age_frames: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SuppressorTelemetry {
    pub active_band_count: usize,
    pub max_reduction_db: f32,
    pub avg_reduction_db: f32,
    pub rms_input_db: f32,
    pub rms_output_db: f32,
    pub peak_input_db: f32,
    pub peak_output_db: f32,
    pub peak_resonance_freq_hz: f32,
    pub spectral_crest_db: f32,
    pub total_frames_processed: u64,
    pub bands: [BandTelemetry; MAX_NOTCH_BANDS],
}

impl Default for SuppressorTelemetry {
    fn default() -> Self {
        Self {
            active_band_count: 0,
            max_reduction_db: 0.0,
            avg_reduction_db: 0.0,
            rms_input_db: MIN_DB_FLOOR as f32,
            rms_output_db: MIN_DB_FLOOR as f32,
            peak_input_db: MIN_DB_FLOOR as f32,
            peak_output_db: MIN_DB_FLOOR as f32,
            peak_resonance_freq_hz: 0.0,
            spectral_crest_db: 0.0,
            total_frames_processed: 0,
            bands: [BandTelemetry::default(); MAX_NOTCH_BANDS],
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct NotchBand {
    active: bool,
    pinned: bool,
    target_freq_hz: f64,
    current_freq_hz: f64,
    current_q: f64,
    current_reduction_db: f64,
    last_prominence_db: f64,
    freq_smoother: OnePoleSmoother,
    q_smoother: OnePoleSmoother,
    envelope: BallisticEnvelope,
    coeffs: BiquadCoeffs,
    state_l: BiquadState,
    state_r: BiquadState,
    hold_frames: usize,
    miss_frames: usize,
    age_frames: u32,
    pinned_depth_db: f64,
}

impl NotchBand {
    fn new(config: &SuppressorConfig) -> Self {
        let mid_freq = log_lerp(config.min_freq_hz, config.max_freq_hz, 0.5);
        let init_q = 0.5 * (config.min_q as f64 + config.max_q as f64);
        Self {
            active: false,
            pinned: false,
            target_freq_hz: mid_freq,
            current_freq_hz: mid_freq,
            current_q: init_q,
            current_reduction_db: 0.0,
            last_prominence_db: 0.0,
            freq_smoother: OnePoleSmoother::new(
                mid_freq,
                config.freq_smooth_ms as f64,
                config.sample_rate,
            ),
            q_smoother: OnePoleSmoother::new(init_q, 25.0, config.sample_rate),
            envelope: BallisticEnvelope::new(
                config.attack_ms as f64,
                config.release_ms as f64,
                config.sample_rate,
            ),
            coeffs: BiquadCoeffs::identity(),
            state_l: BiquadState::default(),
            state_r: BiquadState::default(),
            hold_frames: 0,
            miss_frames: 0,
            age_frames: 0,
            pinned_depth_db: 0.0,
        }
    }

    fn update_config(&mut self, config: &SuppressorConfig) {
        self.freq_smoother
            .set_time_ms(config.freq_smooth_ms as f64, config.sample_rate);
        self.q_smoother.set_time_ms(25.0, config.sample_rate);
        self.envelope.update_times(
            config.attack_ms as f64,
            config.release_ms as f64,
            config.sample_rate,
        );
    }

    fn reset(&mut self) {
        self.active = self.pinned;
        if !self.pinned {
            self.last_prominence_db = 0.0;
            self.hold_frames = 0;
            self.miss_frames = 0;
            self.age_frames = 0;
        }
        self.current_reduction_db = 0.0;
        self.envelope.reset();
        self.coeffs = BiquadCoeffs::identity();
        self.state_l.reset();
        self.state_r.reset();
    }

    fn assign_peak(&mut self, peak: &ResonancePeak, config: &SuppressorConfig) {
        let freq_target = match config.tracking_mode {
            TrackingMode::Adaptive => peak.freq_hz,
            TrackingMode::Stationary => {
                if self.active {
                    self.target_freq_hz
                } else {
                    peak.freq_hz
                }
            }
            TrackingMode::HarmonicLock => {
                if self.active && self.current_freq_hz > 100.0 {
                    let ratio = peak.freq_hz / self.current_freq_hz;
                    if ratio > 0.9 && ratio < 1.1 {
                        0.7 * self.target_freq_hz + 0.3 * peak.freq_hz
                    } else {
                        peak.freq_hz
                    }
                } else {
                    peak.freq_hz
                }
            }
        };

        if !self.active {
            self.active = true;
            self.freq_smoother.snap(freq_target);
            self.q_smoother.snap(peak.suggested_q);
            self.age_frames = 1;
        } else {
            self.freq_smoother.set_target(freq_target);
            self.q_smoother.set_target(peak.suggested_q);
            self.age_frames = self.age_frames.saturating_add(1);
        }
        self.target_freq_hz = freq_target;
        self.last_prominence_db = peak.prominence_db;
        self.hold_frames = DEFAULT_HOLD_FRAMES;
        self.miss_frames = 0;
    }

    fn mark_miss(&mut self) {
        if self.pinned {
            return;
        }
        if self.hold_frames > 0 {
            self.hold_frames -= 1;
        } else {
            self.miss_frames += 1;
            self.last_prominence_db *= 0.85;
            if self.miss_frames >= DEFAULT_MISS_DEATH_FRAMES && self.current_reduction_db < 0.08 {
                self.active = false;
                self.last_prominence_db = 0.0;
                self.age_frames = 0;
                self.coeffs = BiquadCoeffs::identity();
            }
        }
    }

    fn refresh_coefficients(&mut self, config: &SuppressorConfig) {
        let freq = self.freq_smoother.tick();
        let q = self.q_smoother.tick();
        self.current_freq_hz = clamp_f64(freq, config.min_freq_hz, config.max_freq_hz);
        self.current_q = clamp_f64(q, config.min_q as f64, config.max_q as f64);

        let target_red = if self.pinned {
            clamp_f64(self.pinned_depth_db, 0.0, config.max_depth_db as f64)
        } else if self.active && self.miss_frames == 0 {
            compute_soft_knee_reduction(
                self.last_prominence_db,
                0.0,
                config.soft_knee_db as f64,
                config.max_depth_db as f64,
                config.sensitivity as f64,
            )
        } else {
            0.0
        };

        self.current_reduction_db = self.envelope.tick(target_red);
        if !self.active && !self.pinned && self.current_reduction_db < 0.02 {
            self.coeffs = BiquadCoeffs::identity();
            return;
        }

        let effective_q = match config.topology {
            FilterTopology::PeakingNotch => self.current_q,
            FilterTopology::PureNotch => self.current_q * 1.15,
            FilterTopology::DynamicBell => clamp_f64(self.current_q * 0.65, 1.0, 24.0),
        };

        let next = match config.topology {
            FilterTopology::PeakingNotch | FilterTopology::DynamicBell => BiquadCoeffs::peaking_eq(
                config.sample_rate,
                self.current_freq_hz,
                effective_q,
                -self.current_reduction_db,
            ),
            FilterTopology::PureNotch => {
                let max_d = if config.max_depth_db > 0.1 {
                    config.max_depth_db as f64
                } else {
                    1.0
                };
                let blend = clamp_f64(self.current_reduction_db / max_d, 0.0, 1.0);
                BiquadCoeffs::notch(config.sample_rate, self.current_freq_hz, effective_q, blend)
            }
        };

        if next.is_stable() {
            self.coeffs = next;
        } else {
            self.coeffs = BiquadCoeffs::identity();
        }
    }

    #[inline]
    fn process_left(&mut self, sample: f64) -> f64 {
        self.state_l.process(sample, &self.coeffs)
    }

    #[inline]
    fn process_right(&mut self, sample: f64) -> f64 {
        self.state_r.process(sample, &self.coeffs)
    }

    fn telemetry(&self, index: usize) -> BandTelemetry {
        BandTelemetry {
            index,
            active: self.active || self.pinned,
            pinned: self.pinned,
            freq_hz: self.current_freq_hz as f32,
            q: self.current_q as f32,
            reduction_db: self.current_reduction_db as f32,
            prominence_db: self.last_prominence_db as f32,
            age_frames: self.age_frames,
        }
    }
}

pub struct DynamicResonanceSuppressor {
    config: SuppressorConfig,
    scanner: BandpassScannerBank,
    bands: [NotchBand; MAX_NOTCH_BANDS],
    last_peaks: [ResonancePeak; MAX_NOTCH_BANDS],
    last_peak_count: usize,
    sample_counter: usize,
    total_frames_processed: u64,
    rms_in_avg: f64,
    rms_out_avg: f64,
    peak_in_hold: f64,
    peak_out_hold: f64,
    spectral_crest_db: f64,
    meter_coeff: f64,
    trim_linear: f64,
    wet_smoother: OnePoleSmoother,
    output_trim_smoother: OnePoleSmoother,
    side_bands: [NotchBand; MAX_NOTCH_BANDS],
}

impl DynamicResonanceSuppressor {
    pub fn new(config: SuppressorConfig) -> Result<Self, ResonanceSuppressorError> {
        config.validate()?;
        let default_band = NotchBand::new(&config);
        let trim_lin = db_to_linear_f64(config.output_trim_db as f64);
        Ok(Self {
            scanner: BandpassScannerBank::new(&config),
            bands: [default_band; MAX_NOTCH_BANDS],
            side_bands: [default_band; MAX_NOTCH_BANDS],
            last_peaks: [ResonancePeak::default(); MAX_NOTCH_BANDS],
            last_peak_count: 0,
            sample_counter: 0,
            total_frames_processed: 0,
            rms_in_avg: 0.0,
            rms_out_avg: 0.0,
            peak_in_hold: 0.0,
            peak_out_hold: 0.0,
            spectral_crest_db: 0.0,
            meter_coeff: one_pole_coeff_from_ms(40.0, config.sample_rate),
            trim_linear: trim_lin,
            wet_smoother: OnePoleSmoother::new(config.wet_mix as f64, 15.0, config.sample_rate),
            output_trim_smoother: OnePoleSmoother::new(trim_lin, 15.0, config.sample_rate),
            config,
        })
    }

    pub fn from_preset(
        sample_rate: f64,
        preset: SuppressorPreset,
    ) -> Result<Self, ResonanceSuppressorError> {
        let cfg = SuppressorConfig::from_preset(sample_rate, preset)?;
        Self::new(cfg)
    }

    pub fn config(&self) -> &SuppressorConfig {
        &self.config
    }

    pub fn reconfigure(
        &mut self,
        config: SuppressorConfig,
    ) -> Result<(), ResonanceSuppressorError> {
        config.validate()?;
        self.config = config;
        self.scanner.rebuild(&self.config);
        let mut i = 0;
        while i < MAX_NOTCH_BANDS {
            self.bands[i].update_config(&self.config);
            self.side_bands[i].update_config(&self.config);
            i += 1;
        }
        self.meter_coeff = one_pole_coeff_from_ms(40.0, self.config.sample_rate);
        self.trim_linear = db_to_linear_f64(self.config.output_trim_db as f64);
        self.wet_smoother.set_time_ms(15.0, self.config.sample_rate);
        self.wet_smoother.set_target(self.config.wet_mix as f64);
        self.output_trim_smoother
            .set_time_ms(15.0, self.config.sample_rate);
        self.output_trim_smoother.set_target(self.trim_linear);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.scanner.reset();
        let mut i = 0;
        while i < MAX_NOTCH_BANDS {
            self.bands[i].reset();
            self.side_bands[i].reset();
            i += 1;
        }
        self.last_peaks = [ResonancePeak::default(); MAX_NOTCH_BANDS];
        self.last_peak_count = 0;
        self.sample_counter = 0;
        self.total_frames_processed = 0;
        self.rms_in_avg = 0.0;
        self.rms_out_avg = 0.0;
        self.peak_in_hold = 0.0;
        self.peak_out_hold = 0.0;
        self.spectral_crest_db = 0.0;
    }

    pub fn set_threshold_db(&mut self, threshold_db: f32) -> Result<(), ResonanceSuppressorError> {
        if !threshold_db.is_finite() || threshold_db < -60.0 || threshold_db > 0.0 {
            return Err(ResonanceSuppressorError::InvalidThreshold);
        }
        self.config.threshold_db = threshold_db;
        Ok(())
    }

    pub fn set_max_depth_db(&mut self, max_depth_db: f32) -> Result<(), ResonanceSuppressorError> {
        if !max_depth_db.is_finite() || max_depth_db < 0.0 || max_depth_db > 36.0 {
            return Err(ResonanceSuppressorError::InvalidDepth);
        }
        self.config.max_depth_db = max_depth_db;
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f32) -> Result<(), ResonanceSuppressorError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(ResonanceSuppressorError::InvalidMix);
        }
        self.config.wet_mix = wet_mix;
        self.wet_smoother.set_target(wet_mix as f64);
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, trim_db: f32) -> Result<(), ResonanceSuppressorError> {
        if !trim_db.is_finite() || trim_db < -24.0 || trim_db > 24.0 {
            return Err(ResonanceSuppressorError::InvalidOutputTrim);
        }
        self.config.output_trim_db = trim_db;
        self.trim_linear = db_to_linear_f64(trim_db as f64);
        self.output_trim_smoother.set_target(self.trim_linear);
        Ok(())
    }

    pub fn set_listen_mode(&mut self, mode: ListenMode) {
        self.config.listen_mode = mode;
    }

    pub fn set_stereo_mode(&mut self, mode: StereoMode) {
        self.config.stereo_mode = mode;
    }

    pub fn pin_band(
        &mut self,
        index: usize,
        freq_hz: f64,
        q: f64,
        depth_db: f64,
    ) -> Result<(), ResonanceSuppressorError> {
        if index >= self.config.max_bands || index >= MAX_NOTCH_BANDS {
            return Err(ResonanceSuppressorError::InvalidBandIndex);
        }
        if !freq_hz.is_finite()
            || freq_hz < self.config.min_freq_hz
            || freq_hz > self.config.max_freq_hz
        {
            return Err(ResonanceSuppressorError::InvalidPinnedFrequency);
        }
        if !q.is_finite() || q < self.config.min_q as f64 || q > self.config.max_q as f64 {
            return Err(ResonanceSuppressorError::InvalidQFactor);
        }
        if !depth_db.is_finite() || depth_db < 0.0 || depth_db > self.config.max_depth_db as f64 {
            return Err(ResonanceSuppressorError::InvalidDepth);
        }
        let band = &mut self.bands[index];
        band.pinned = true;
        band.active = true;
        band.target_freq_hz = freq_hz;
        band.current_freq_hz = freq_hz;
        band.current_q = q;
        band.pinned_depth_db = depth_db;
        band.freq_smoother.snap(freq_hz);
        band.q_smoother.snap(q);
        band.refresh_coefficients(&self.config);
        Ok(())
    }

    pub fn unpin_band(&mut self, index: usize) -> Result<(), ResonanceSuppressorError> {
        if index >= MAX_NOTCH_BANDS {
            return Err(ResonanceSuppressorError::InvalidBandIndex);
        }
        let band = &mut self.bands[index];
        band.pinned = false;
        band.pinned_depth_db = 0.0;
        Ok(())
    }

    pub fn force_update_detection(&mut self) {
        self.update_detection_and_bands();
    }

    fn update_detection_and_bands(&mut self) {
        let mut peaks = [ResonancePeak::default(); MAX_NOTCH_BANDS];
        let (peak_count, crest) = self.scanner.detect_peaks(&self.config, &mut peaks);
        self.last_peaks = peaks;
        self.last_peak_count = peak_count;
        self.spectral_crest_db = crest;

        let max_b = if self.config.max_bands < MAX_NOTCH_BANDS {
            self.config.max_bands
        } else {
            MAX_NOTCH_BANDS
        };

        let mut band_matched = [false; MAX_NOTCH_BANDS];
        let mut peak_matched = [false; MAX_NOTCH_BANDS];
        let hyst_ratio = 0.22 + (self.config.hysteresis_db as f64) * 0.02;

        let mut p = 0;
        while p < peak_count {
            let mut best_idx = None;
            let mut best_dist = f64::MAX;
            let mut b = 0;
            while b < max_b {
                if self.bands[b].active && !self.bands[b].pinned && !band_matched[b] {
                    let ratio = peaks[p].freq_hz / self.bands[b].current_freq_hz;
                    let dist = abs_f64(ln_f64(ratio) / LN_2);
                    if dist < hyst_ratio && dist < best_dist {
                        best_dist = dist;
                        best_idx = Some(b);
                    }
                }
                b += 1;
            }
            if let Some(idx) = best_idx {
                self.bands[idx].assign_peak(&peaks[p], &self.config);
                self.side_bands[idx].assign_peak(&peaks[p], &self.config);
                band_matched[idx] = true;
                peak_matched[p] = true;
            }
            p += 1;
        }

        let mut p2 = 0;
        while p2 < peak_count {
            if !peak_matched[p2] {
                let mut free_idx = None;
                let mut b = 0;
                while b < max_b {
                    if !self.bands[b].active && !self.bands[b].pinned && !band_matched[b] {
                        free_idx = Some(b);
                        break;
                    }
                    b += 1;
                }
                if free_idx.is_none() {
                    let mut weakest_prom = peaks[p2].prominence_db;
                    let mut b2 = 0;
                    while b2 < max_b {
                        if !self.bands[b2].pinned
                            && !band_matched[b2]
                            && self.bands[b2].last_prominence_db < weakest_prom
                        {
                            weakest_prom = self.bands[b2].last_prominence_db;
                            free_idx = Some(b2);
                        }
                        b2 += 1;
                    }
                }
                if let Some(idx) = free_idx {
                    self.bands[idx].assign_peak(&peaks[p2], &self.config);
                    self.side_bands[idx].assign_peak(&peaks[p2], &self.config);
                    band_matched[idx] = true;
                    peak_matched[p2] = true;
                }
            }
            p2 += 1;
        }

        let mut b3 = 0;
        while b3 < MAX_NOTCH_BANDS {
            if b3 >= max_b && !self.bands[b3].pinned {
                self.bands[b3].mark_miss();
                self.side_bands[b3].mark_miss();
            } else if !band_matched[b3] {
                self.bands[b3].mark_miss();
                self.side_bands[b3].mark_miss();
            }
            b3 += 1;
        }
    }

    #[inline]
    pub fn process_f64_pair(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let dry_l = sanitize_f64(left_in);
        let dry_r = sanitize_f64(right_in);

        let linked = matches!(
            self.config.stereo_mode,
            StereoMode::StereoLinked | StereoMode::MidOnly | StereoMode::SideOnly
        );
        self.scanner.feed_stereo(dry_l, dry_r, linked);

        if self.sample_counter == 0 {
            self.update_detection_and_bands();
        }
        self.sample_counter += 1;
        if self.sample_counter >= DETECTION_INTERVAL_SAMPLES {
            self.sample_counter = 0;
        }

        let max_b = if self.config.max_bands < MAX_NOTCH_BANDS {
            self.config.max_bands
        } else {
            MAX_NOTCH_BANDS
        };

        let mut i = 0;
        while i < max_b {
            self.bands[i].refresh_coefficients(&self.config);
            if matches!(
                self.config.stereo_mode,
                StereoMode::MidSideIndependent | StereoMode::DualMono
            ) {
                self.side_bands[i].refresh_coefficients(&self.config);
            }
            i += 1;
        }

        let (wet_l, wet_r) = match self.config.stereo_mode {
            StereoMode::StereoLinked => {
                let mut l = dry_l;
                let mut r = dry_r;
                let mut b = 0;
                while b < max_b {
                    if self.bands[b].active || self.bands[b].pinned {
                        l = self.bands[b].process_left(l);
                        r = self.bands[b].process_right(r);
                    }
                    b += 1;
                }
                (l, r)
            }
            StereoMode::DualMono => {
                let mut l = dry_l;
                let mut r = dry_r;
                let mut b = 0;
                while b < max_b {
                    if self.bands[b].active || self.bands[b].pinned {
                        l = self.bands[b].process_left(l);
                    }
                    if self.side_bands[b].active || self.side_bands[b].pinned {
                        r = self.side_bands[b].process_right(r);
                    }
                    b += 1;
                }
                (l, r)
            }
            StereoMode::MidOnly => {
                let (mut mid, side) = ms_encode(dry_l, dry_r);
                let mut b = 0;
                while b < max_b {
                    if self.bands[b].active || self.bands[b].pinned {
                        mid = self.bands[b].process_left(mid);
                    }
                    b += 1;
                }
                ms_decode(mid, side)
            }
            StereoMode::SideOnly => {
                let (mid, mut side) = ms_encode(dry_l, dry_r);
                let mut b = 0;
                while b < max_b {
                    if self.bands[b].active || self.bands[b].pinned {
                        side = self.bands[b].process_right(side);
                    }
                    b += 1;
                }
                ms_decode(mid, side)
            }
            StereoMode::MidSideIndependent => {
                let (mut mid, mut side) = ms_encode(dry_l, dry_r);
                let mut b = 0;
                while b < max_b {
                    if self.bands[b].active || self.bands[b].pinned {
                        mid = self.bands[b].process_left(mid);
                    }
                    if self.side_bands[b].active || self.side_bands[b].pinned {
                        side = self.side_bands[b].process_right(side);
                    }
                    b += 1;
                }
                ms_decode(mid, side)
            }
        };

        let mix = clamp_f64(self.wet_smoother.tick(), 0.0, 1.0);
        let trim = self.output_trim_smoother.tick();

        let (out_l, out_r) = match self.config.listen_mode {
            ListenMode::Processed => (
                sanitize_f64((dry_l * (1.0 - mix) + wet_l * mix) * trim),
                sanitize_f64((dry_r * (1.0 - mix) + wet_r * mix) * trim),
            ),
            ListenMode::Delta => (
                sanitize_f64((dry_l - wet_l) * mix * trim),
                sanitize_f64((dry_r - wet_r) * mix * trim),
            ),
            ListenMode::Bypass => (sanitize_f64(dry_l), sanitize_f64(dry_r)),
        };

        let in_sq = 0.5 * (dry_l * dry_l + dry_r * dry_r);
        let out_sq = 0.5 * (out_l * out_l + out_r * out_r);
        self.rms_in_avg = sanitize_f64(in_sq + self.meter_coeff * (self.rms_in_avg - in_sq));
        self.rms_out_avg = sanitize_f64(out_sq + self.meter_coeff * (self.rms_out_avg - out_sq));

        let in_pk = if abs_f64(dry_l) > abs_f64(dry_r) {
            abs_f64(dry_l)
        } else {
            abs_f64(dry_r)
        };
        let out_pk = if abs_f64(out_l) > abs_f64(out_r) {
            abs_f64(out_l)
        } else {
            abs_f64(out_r)
        };
        if in_pk > self.peak_in_hold {
            self.peak_in_hold = in_pk;
        } else {
            self.peak_in_hold *= 0.9995;
        }
        if out_pk > self.peak_out_hold {
            self.peak_out_hold = out_pk;
        } else {
            self.peak_out_hold *= 0.9995;
        }

        self.total_frames_processed = self.total_frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (ol, or) = self.process_f64_pair(left as f64, right as f64);
        (sanitize_f32(ol as f32), sanitize_f32(or as f32))
    }

    #[inline]
    pub fn process_mono_sample(&mut self, sample: f32) -> f32 {
        let (ol, _) = self.process_sample(sample, sample);
        ol
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ResonanceSuppressorError> {
        if left.len() != right.len() {
            return Err(ResonanceSuppressorError::BufferLengthMismatch);
        }
        if left.is_empty() {
            return Ok(());
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_block(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), ResonanceSuppressorError> {
        if buffer.is_empty() {
            return Ok(());
        }
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_mono_sample(buffer[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), ResonanceSuppressorError> {
        if buffer.len() % 2 != 0 {
            return Err(ResonanceSuppressorError::InvalidChannelCount);
        }
        let mut i = 0;
        while i < buffer.len() {
            let (ol, or) = self.process_sample(buffer[i], buffer[i + 1]);
            buffer[i] = ol;
            buffer[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn active_bands(&self) -> usize {
        let mut count = 0usize;
        let mut i = 0;
        while i < MAX_NOTCH_BANDS {
            if self.bands[i].active || self.bands[i].pinned {
                count += 1;
            }
            i += 1;
        }
        count
    }

    pub fn max_current_reduction_db(&self) -> f32 {
        let mut max_r = 0.0f64;
        let mut i = 0;
        while i < MAX_NOTCH_BANDS {
            if self.bands[i].current_reduction_db > max_r {
                max_r = self.bands[i].current_reduction_db;
            }
            i += 1;
        }
        max_r as f32
    }

    pub fn band_telemetry(&self, index: usize) -> Result<BandTelemetry, ResonanceSuppressorError> {
        if index >= MAX_NOTCH_BANDS {
            return Err(ResonanceSuppressorError::InvalidBandIndex);
        }
        Ok(self.bands[index].telemetry(index))
    }

    pub fn telemetry(&self) -> SuppressorTelemetry {
        let mut snap = SuppressorTelemetry::default();
        let mut active_count = 0usize;
        let mut max_red = 0.0f64;
        let mut sum_red = 0.0f64;
        let mut dominant_freq = 0.0f64;
        let mut dominant_prom = 0.0f64;
        let mut i = 0;
        while i < MAX_NOTCH_BANDS {
            let bt = self.bands[i].telemetry(i);
            snap.bands[i] = bt;
            if bt.active {
                active_count += 1;
                sum_red += self.bands[i].current_reduction_db;
                if self.bands[i].current_reduction_db > max_red {
                    max_red = self.bands[i].current_reduction_db;
                }
                if self.bands[i].last_prominence_db > dominant_prom {
                    dominant_prom = self.bands[i].last_prominence_db;
                    dominant_freq = self.bands[i].current_freq_hz;
                }
            }
            i += 1;
        }
        snap.active_band_count = active_count;
        snap.max_reduction_db = max_red as f32;
        snap.avg_reduction_db = if active_count > 0 {
            (sum_red / (active_count as f64)) as f32
        } else {
            0.0
        };
        snap.rms_input_db = linear_to_db_f64(sqrt_f64(self.rms_in_avg)) as f32;
        snap.rms_output_db = linear_to_db_f64(sqrt_f64(self.rms_out_avg)) as f32;
        snap.peak_input_db = linear_to_db_f64(self.peak_in_hold) as f32;
        snap.peak_output_db = linear_to_db_f64(self.peak_out_hold) as f32;
        snap.peak_resonance_freq_hz = dominant_freq as f32;
        snap.spectral_crest_db = self.spectral_crest_db as f32;
        snap.total_frames_processed = self.total_frames_processed;
        snap
    }

    pub fn detected_peaks(&self) -> ([ResonancePeak; MAX_NOTCH_BANDS], usize) {
        (self.last_peaks, self.last_peak_count)
    }

    pub fn spectrum_snapshot(&self) -> MagnitudeSpectrumSnapshot {
        MagnitudeSpectrumSnapshot {
            frequencies_hz: self.scanner.snapshot_freqs(),
            energies_db: self.scanner.snapshot_energies(),
            baselines_db: self.scanner.snapshot_baselines(),
            crest_db: self.spectral_crest_db as f32,
        }
    }

    pub fn frequency_response_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        let mut total_db = 0.0;
        let max_b = if self.config.max_bands < MAX_NOTCH_BANDS {
            self.config.max_bands
        } else {
            MAX_NOTCH_BANDS
        };
        let mut i = 0;
        while i < max_b {
            if self.bands[i].active || self.bands[i].pinned {
                total_db += self.bands[i]
                    .coeffs
                    .magnitude_response_db(self.config.sample_rate, freq_hz);
            }
            i += 1;
        }
        clamp_f64(total_db, -48.0, 24.0)
    }

    pub fn sample_response_curve(
        &self,
        freqs_hz: &[f64],
        out_db: &mut [f64],
    ) -> Result<(), ResonanceSuppressorError> {
        if freqs_hz.len() != out_db.len() {
            return Err(ResonanceSuppressorError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < freqs_hz.len() {
            if !freqs_hz[i].is_finite() || freqs_hz[i] <= 0.0 {
                return Err(ResonanceSuppressorError::NonFiniteInput);
            }
            out_db[i] = self.frequency_response_db(freqs_hz[i]);
            i += 1;
        }
        Ok(())
    }
}

pub fn estimate_harshness_index(snapshot: &MagnitudeSpectrumSnapshot) -> f32 {
    let mut excess_sum = 0.0f64;
    let mut count = 0usize;
    let mut i = 0;
    while i < SCAN_BINS {
        let f = snapshot.frequencies_hz[i] as f64;
        if f >= 1_800.0 && f <= 9_500.0 {
            let excess = (snapshot.energies_db[i] - snapshot.baselines_db[i]) as f64;
            if excess > 0.0 {
                excess_sum += excess;
            }
            count += 1;
        }
        i += 1;
    }
    if count == 0 {
        return 0.0;
    }
    let avg_excess = excess_sum / (count as f64);
    clamp_f64(avg_excess / 12.0, 0.0, 1.0) as f32
}

pub fn compute_energy_summary_db(samples: &[f32]) -> (f32, f32) {
    if samples.is_empty() {
        return (MIN_DB_FLOOR as f32, MIN_DB_FLOOR as f32);
    }
    let mut sq_sum = 0.0f64;
    let mut peak = 0.0f64;
    let mut i = 0;
    while i < samples.len() {
        let s = sanitize_f64(samples[i] as f64);
        sq_sum += s * s;
        let a = abs_f64(s);
        if a > peak {
            peak = a;
        }
        i += 1;
    }
    let rms = sqrt_f64(sq_sum / (samples.len() as f64));
    (linear_to_db_f64(rms) as f32, linear_to_db_f64(peak) as f32)
}

#[cfg(test)]
mod tests;
