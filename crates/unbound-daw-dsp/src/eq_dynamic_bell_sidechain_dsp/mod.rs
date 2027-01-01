use core::error::Error;
use core::fmt;

const TAU: f64 = 6.28318530717958647692;
const HALF_PI: f64 = 1.57079632679489661923;
const QUARTER_PI: f64 = 0.78539816339744830962;
const LN_2: f64 = 0.69314718055994530942;
const LN_10: f64 = 2.30258509299404568402;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const MIN_DB_FLOOR: f64 = -120.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_SC_Q: f64 = 0.25;
const MAX_SC_Q: f64 = 20.0;
const MIN_GAIN_DB: f64 = -36.0;
const MAX_GAIN_DB: f64 = 36.0;
const MIN_PARAM_GAIN_DB: f64 = -24.0;
const MAX_PARAM_GAIN_DB: f64 = 24.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 6.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 3000.0;
const MIN_PARAM_SMOOTH_MS: f64 = 0.5;
const MAX_PARAM_SMOOTH_MS: f64 = 200.0;
const MIN_GAIN_SMOOTH_MS: f64 = 0.5;
const MAX_GAIN_SMOOTH_MS: f64 = 100.0;
const BYPASS_SMOOTH_MS: f64 = 8.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicBellError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidQFactor,
    InvalidStaticGain,
    InvalidDynamicRange,
    InvalidGainClampBounds,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSidechainFreq,
    InvalidSidechainQ,
    InvalidSidechainTrim,
    InvalidLinkAmount,
    InvalidHybridBlend,
    InvalidSmoothingMs,
    InvalidMix,
    InvalidOutputTrim,
}

impl DynamicBellError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidCenterFrequency => "钟形中心频率无效，必须在 20 Hz 至 0.45 倍采样率之间。",
            Self::InvalidQFactor => "钟形品质因数 Q 无效，必须在 0.1 至 24.0 之间。",
            Self::InvalidStaticGain => "静态增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
            Self::InvalidDynamicRange => "动态增益范围无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
            Self::InvalidGainClampBounds => {
                "增益钳位上下限无效，需满足 -36.0 <= 下限 <= 0.0 <= 上限 <= +36.0 dB。"
            }
            Self::InvalidThresholdDb => "侧链阈值无效，必须在 -60.0 dB 至 +6.0 dB 之间。",
            Self::InvalidRatio => "压缩或扩展比率无效，必须在 1.0 至 20.0 之间。",
            Self::InvalidKneeWidth => "软拐点宽度无效，必须在 0.0 dB 至 24.0 dB 之间。",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.1 ms 至 500.0 ms 之间。",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 3000.0 ms 之间。",
            Self::InvalidSidechainFreq => {
                "侧链带通中心频率无效，必须在 20 Hz 至 0.45 倍采样率之间。"
            }
            Self::InvalidSidechainQ => "侧链带通品质因数 Q 无效，必须在 0.25 至 20.0 之间。",
            Self::InvalidSidechainTrim => {
                "侧链输入微调增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。"
            }
            Self::InvalidLinkAmount => "立体声联动系数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidHybridBlend => "峰值均方根混合比例无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidSmoothingMs => "平滑时间常数无效，超出允许区间。",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputTrim => "输出微调增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
        }
    }
}

impl fmt::Display for DynamicBellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DynamicBellError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    Compress,
    Expand,
    Bidirectional,
}

impl DynamicMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compress => "动态衰减压缩",
            Self::Expand => "动态向上扩展",
            Self::Bidirectional => "双向动态均衡",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Compress => 0,
            Self::Expand => 1,
            Self::Bidirectional => 2,
        }
    }
}

impl fmt::Display for DynamicMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值包络检测",
            Self::Rms => "均方根能量检测",
            Self::Hybrid => "峰值均方根混合检测",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Peak => 0,
            Self::Rms => 1,
            Self::Hybrid => 2,
        }
    }
}

impl fmt::Display for DetectorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

impl SidechainSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Internal => "内部音频侧链",
            Self::External => "外部独立侧链",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Internal => 0,
            Self::External => 1,
        }
    }
}

impl fmt::Display for SidechainSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoMode {
    DualMono,
    StereoLinked,
    MidOnly,
    SideOnly,
}

impl StereoMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DualMono => "双单声道独立",
            Self::StereoLinked => "立体声联动",
            Self::MidOnly => "仅中置声道",
            Self::SideOnly => "仅侧翼声道",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::DualMono => 0,
            Self::StereoLinked => 1,
            Self::MidOnly => 2,
            Self::SideOnly => 3,
        }
    }
}

impl fmt::Display for StereoMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicBellPreset {
    FlatNeutral,
    VocalDeHarsh,
    KickBoomControl,
    SnarePresenceLift,
    GuitarPalmMuteTame,
    MasterSibilanceTame,
}

impl DynamicBellPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FlatNeutral => "中性直通基准",
            Self::VocalDeHarsh => "人声刺耳频段柔化",
            Self::KickBoomControl => "底鼓轰鸣动态收敛",
            Self::SnarePresenceLift => "军鼓临场质感扩展",
            Self::GuitarPalmMuteTame => "吉他闷音低中频抑制",
            Self::MasterSibilanceTame => "母带齿音精细控制",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::FlatNeutral => 0,
            Self::VocalDeHarsh => 1,
            Self::KickBoomControl => 2,
            Self::SnarePresenceLift => 3,
            Self::GuitarPalmMuteTame => 4,
            Self::MasterSibilanceTame => 5,
        }
    }
}

impl fmt::Display for DynamicBellPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicBellParams {
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub q_factor: f64,
    pub static_gain_db: f64,
    pub dynamic_range_db: f64,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub sidechain_freq_hz: f64,
    pub sidechain_q: f64,
    pub sidechain_trim_db: f64,
    pub sidechain_source: SidechainSource,
    pub detector_mode: DetectorMode,
    pub dynamic_mode: DynamicMode,
    pub stereo_mode: StereoMode,
    pub stereo_link: f64,
    pub hybrid_peak_blend: f64,
    pub param_smooth_ms: f64,
    pub gain_smooth_ms: f64,
    pub auto_q_couple: bool,
    pub mix: f64,
    pub output_trim_db: f64,
    pub bypass: bool,
    pub sidechain_listen: bool,
}

impl Default for DynamicBellParams {
    fn default() -> Self {
        Self::from_preset(DynamicBellPreset::FlatNeutral, 48000.0)
    }
}

impl DynamicBellParams {
    pub fn from_preset(preset: DynamicBellPreset, sample_rate_hz: f64) -> Self {
        let base_sr = if sample_rate_hz.is_finite() {
            clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
        } else {
            48000.0
        };
        let mut p = Self {
            sample_rate_hz: base_sr,
            center_freq_hz: 1000.0,
            q_factor: 1.4,
            static_gain_db: 0.0,
            dynamic_range_db: 0.0,
            min_gain_db: -24.0,
            max_gain_db: 24.0,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_width_db: 6.0,
            attack_ms: 8.0,
            release_ms: 120.0,
            sidechain_freq_hz: 1000.0,
            sidechain_q: 2.0,
            sidechain_trim_db: 0.0,
            sidechain_source: SidechainSource::Internal,
            detector_mode: DetectorMode::Hybrid,
            dynamic_mode: DynamicMode::Compress,
            stereo_mode: StereoMode::StereoLinked,
            stereo_link: 1.0,
            hybrid_peak_blend: 0.35,
            param_smooth_ms: 12.0,
            gain_smooth_ms: 4.0,
            auto_q_couple: true,
            mix: 1.0,
            output_trim_db: 0.0,
            bypass: false,
            sidechain_listen: false,
        };
        match preset {
            DynamicBellPreset::FlatNeutral => {}
            DynamicBellPreset::VocalDeHarsh => {
                p.center_freq_hz = 3200.0;
                p.q_factor = 3.2;
                p.dynamic_range_db = -8.0;
                p.threshold_db = -22.0;
                p.ratio = 4.0;
                p.knee_width_db = 8.0;
                p.attack_ms = 3.0;
                p.release_ms = 85.0;
                p.sidechain_freq_hz = 3400.0;
                p.sidechain_q = 4.0;
                p.detector_mode = DetectorMode::Hybrid;
                p.dynamic_mode = DynamicMode::Compress;
            }
            DynamicBellPreset::KickBoomControl => {
                p.center_freq_hz = 220.0;
                p.q_factor = 2.6;
                p.dynamic_range_db = -10.0;
                p.threshold_db = -16.0;
                p.ratio = 5.0;
                p.knee_width_db = 6.0;
                p.attack_ms = 6.0;
                p.release_ms = 140.0;
                p.sidechain_freq_hz = 200.0;
                p.sidechain_q = 2.5;
                p.detector_mode = DetectorMode::Rms;
                p.dynamic_mode = DynamicMode::Compress;
            }
            DynamicBellPreset::SnarePresenceLift => {
                p.center_freq_hz = 4200.0;
                p.q_factor = 1.8;
                p.dynamic_range_db = 6.0;
                p.threshold_db = -20.0;
                p.ratio = 2.5;
                p.knee_width_db = 5.0;
                p.attack_ms = 1.5;
                p.release_ms = 90.0;
                p.sidechain_freq_hz = 2600.0;
                p.sidechain_q = 1.8;
                p.detector_mode = DetectorMode::Peak;
                p.dynamic_mode = DynamicMode::Expand;
            }
            DynamicBellPreset::GuitarPalmMuteTame => {
                p.center_freq_hz = 165.0;
                p.q_factor = 3.5;
                p.dynamic_range_db = -9.0;
                p.threshold_db = -19.0;
                p.ratio = 4.5;
                p.knee_width_db = 7.0;
                p.attack_ms = 5.0;
                p.release_ms = 110.0;
                p.sidechain_freq_hz = 165.0;
                p.sidechain_q = 3.8;
                p.detector_mode = DetectorMode::Rms;
                p.dynamic_mode = DynamicMode::Compress;
            }
            DynamicBellPreset::MasterSibilanceTame => {
                p.center_freq_hz = 6800.0;
                p.q_factor = 4.0;
                p.dynamic_range_db = -5.5;
                p.threshold_db = -24.0;
                p.ratio = 3.2;
                p.knee_width_db = 6.0;
                p.attack_ms = 1.2;
                p.release_ms = 65.0;
                p.sidechain_freq_hz = 7000.0;
                p.sidechain_q = 4.5;
                p.detector_mode = DetectorMode::Peak;
                p.dynamic_mode = DynamicMode::Compress;
            }
        }
        p
    }

    pub fn validate(&self) -> Result<(), DynamicBellError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DynamicBellError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !in_range(self.center_freq_hz, MIN_FREQ_HZ, max_freq) {
            return Err(DynamicBellError::InvalidCenterFrequency);
        }
        if !in_range(self.q_factor, MIN_Q, MAX_Q) {
            return Err(DynamicBellError::InvalidQFactor);
        }
        if !in_range(self.static_gain_db, MIN_PARAM_GAIN_DB, MAX_PARAM_GAIN_DB) {
            return Err(DynamicBellError::InvalidStaticGain);
        }
        if !in_range(self.dynamic_range_db, MIN_PARAM_GAIN_DB, MAX_PARAM_GAIN_DB) {
            return Err(DynamicBellError::InvalidDynamicRange);
        }
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || self.min_gain_db < MIN_GAIN_DB
            || self.min_gain_db > 0.0
            || self.max_gain_db < 0.0
            || self.max_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicBellError::InvalidGainClampBounds);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DynamicBellError::InvalidThresholdDb);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DynamicBellError::InvalidRatio);
        }
        if !in_range(self.knee_width_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(DynamicBellError::InvalidKneeWidth);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(DynamicBellError::InvalidAttackMs);
        }
        if !in_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(DynamicBellError::InvalidReleaseMs);
        }
        if !in_range(self.sidechain_freq_hz, MIN_FREQ_HZ, max_freq) {
            return Err(DynamicBellError::InvalidSidechainFreq);
        }
        if !in_range(self.sidechain_q, MIN_SC_Q, MAX_SC_Q) {
            return Err(DynamicBellError::InvalidSidechainQ);
        }
        if !in_range(self.sidechain_trim_db, MIN_PARAM_GAIN_DB, MAX_PARAM_GAIN_DB) {
            return Err(DynamicBellError::InvalidSidechainTrim);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(DynamicBellError::InvalidLinkAmount);
        }
        if !in_range(self.hybrid_peak_blend, 0.0, 1.0) {
            return Err(DynamicBellError::InvalidHybridBlend);
        }
        if !in_range(
            self.param_smooth_ms,
            MIN_PARAM_SMOOTH_MS,
            MAX_PARAM_SMOOTH_MS,
        ) {
            return Err(DynamicBellError::InvalidSmoothingMs);
        }
        if !in_range(self.gain_smooth_ms, MIN_GAIN_SMOOTH_MS, MAX_GAIN_SMOOTH_MS) {
            return Err(DynamicBellError::InvalidSmoothingMs);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(DynamicBellError::InvalidMix);
        }
        if !in_range(self.output_trim_db, MIN_PARAM_GAIN_DB, MAX_PARAM_GAIN_DB) {
            return Err(DynamicBellError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RbjBiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl RbjBiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn peaking_eq(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Self::identity();
        }
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        let fc = clamp_f64(freq_hz, MIN_FREQ_HZ, max_freq);
        let safe_q = clamp_f64(q, MIN_Q, MAX_Q);
        let safe_gain = clamp_f64(gain_db, MIN_GAIN_DB, MAX_GAIN_DB);
        if abs_f64(safe_gain) < 1.0e-6 {
            return Self::identity();
        }
        let amp = pow10_f64(safe_gain / 40.0);
        let omega = TAU * fc / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha / amp;
        if abs_f64(a0) < 1.0e-12 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * amp) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * amp) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / amp) * inv_a0,
        }
    }

    pub fn bandpass_constant_peak(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Self::identity();
        }
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        let fc = clamp_f64(freq_hz, MIN_FREQ_HZ, max_freq);
        let safe_q = clamp_f64(q, MIN_SC_Q, MAX_SC_Q);
        let omega = TAU * fc / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        if abs_f64(a0) < 1.0e-12 {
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

    pub fn magnitude_response(self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 1.0;
        }
        let fc = clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5);
        let omega = TAU * fc / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(omega);
        let (s2, c2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= 1.0e-24 {
            return 1.0;
        }
        sqrt_f64(num_sq / den_sq)
    }

    pub fn magnitude_response_db(self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        linear_to_db(self.magnitude_response(sample_rate_hz, freq_hz))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadTdf2 {
    z1: f64,
    z2: f64,
}

impl BiquadTdf2 {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: &RbjBiquadCoeffs) -> f64 {
        let x = sanitize_sample(input);
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, smooth_ms: f64, sample_rate_hz: f64) -> Self {
        let safe = if initial.is_finite() { initial } else { 0.0 };
        Self {
            current: safe,
            target: safe,
            coeff: time_ms_to_coeff(smooth_ms, sample_rate_hz),
        }
    }

    fn set_time(&mut self, smooth_ms: f64, sample_rate_hz: f64) {
        self.coeff = time_ms_to_coeff(smooth_ms, sample_rate_hz);
    }

    fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        let delta = self.target - self.current;
        if abs_f64(delta) < 1.0e-12 {
            self.current = self.target;
        } else {
            self.current = self.target - self.coeff * delta;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SidechainEnvelopeDetector {
    peak_env: f64,
    rms_sq_env: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl SidechainEnvelopeDetector {
    fn new(attack_ms: f64, release_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            peak_env: 0.0,
            rms_sq_env: 0.0,
            attack_coeff: time_ms_to_coeff(attack_ms, sample_rate_hz),
            release_coeff: time_ms_to_coeff(release_ms, sample_rate_hz),
        }
    }

    fn update_times(&mut self, attack_ms: f64, release_ms: f64, sample_rate_hz: f64) {
        self.attack_coeff = time_ms_to_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(release_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_sq_env = 0.0;
    }

    fn process(&mut self, input: f64, mode: DetectorMode, hybrid_peak_blend: f64) -> f64 {
        let x = sanitize_sample(input);
        let rect = abs_f64(x);
        let peak_c = if rect > self.peak_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.peak_env = flush_denormal(rect + peak_c * (self.peak_env - rect));

        let sq = x * x;
        let rms_c = if sq > self.rms_sq_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_sq_env = flush_denormal(sq + rms_c * (self.rms_sq_env - sq));
        let rms_env = if self.rms_sq_env > 0.0 {
            sqrt_f64(self.rms_sq_env)
        } else {
            0.0
        };

        match mode {
            DetectorMode::Peak => self.peak_env,
            DetectorMode::Rms => rms_env,
            DetectorMode::Hybrid => {
                let b = clamp_f64(hybrid_peak_blend, 0.0, 1.0);
                b * self.peak_env + (1.0 - b) * rms_env
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicBellTelemetry {
    pub detector_level_db_l: f64,
    pub detector_level_db_r: f64,
    pub dynamic_gain_db_l: f64,
    pub dynamic_gain_db_r: f64,
    pub total_bell_gain_db_l: f64,
    pub total_bell_gain_db_r: f64,
    pub peak_in: f64,
    pub peak_out: f64,
    pub processed_frames: u64,
    pub state_digest: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicBellSidechainProcessor {
    params: DynamicBellParams,
    bell_l: BiquadTdf2,
    bell_r: BiquadTdf2,
    sc_bp_l: BiquadTdf2,
    sc_bp_r: BiquadTdf2,
    det_l: SidechainEnvelopeDetector,
    det_r: SidechainEnvelopeDetector,
    coeffs_l: RbjBiquadCoeffs,
    coeffs_r: RbjBiquadCoeffs,
    sc_coeffs: RbjBiquadCoeffs,
    freq_smooth: OnePoleSmoother,
    q_smooth: OnePoleSmoother,
    static_gain_smooth: OnePoleSmoother,
    dyn_range_smooth: OnePoleSmoother,
    dyn_gain_l_smooth: OnePoleSmoother,
    dyn_gain_r_smooth: OnePoleSmoother,
    mix_smooth: OnePoleSmoother,
    out_trim_smooth: OnePoleSmoother,
    bypass_smooth: OnePoleSmoother,
    last_det_db_l: f64,
    last_det_db_r: f64,
    last_dyn_db_l: f64,
    last_dyn_db_r: f64,
    last_total_db_l: f64,
    last_total_db_r: f64,
    peak_in: f64,
    peak_out: f64,
    processed_frames: u64,
}

impl DynamicBellSidechainProcessor {
    pub fn new(params: DynamicBellParams) -> Result<Self, DynamicBellError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        let sc_coeffs = RbjBiquadCoeffs::bandpass_constant_peak(
            sr,
            params.sidechain_freq_hz,
            params.sidechain_q,
        );
        let bell_coeffs = RbjBiquadCoeffs::peaking_eq(
            sr,
            params.center_freq_hz,
            params.q_factor,
            params.static_gain_db,
        );
        let out_trim_lin = db_to_linear(params.output_trim_db);
        let bypass_val = if params.bypass { 1.0 } else { 0.0 };
        Ok(Self {
            params,
            bell_l: BiquadTdf2::new(),
            bell_r: BiquadTdf2::new(),
            sc_bp_l: BiquadTdf2::new(),
            sc_bp_r: BiquadTdf2::new(),
            det_l: SidechainEnvelopeDetector::new(params.attack_ms, params.release_ms, sr),
            det_r: SidechainEnvelopeDetector::new(params.attack_ms, params.release_ms, sr),
            coeffs_l: bell_coeffs,
            coeffs_r: bell_coeffs,
            sc_coeffs,
            freq_smooth: OnePoleSmoother::new(params.center_freq_hz, params.param_smooth_ms, sr),
            q_smooth: OnePoleSmoother::new(params.q_factor, params.param_smooth_ms, sr),
            static_gain_smooth: OnePoleSmoother::new(
                params.static_gain_db,
                params.param_smooth_ms,
                sr,
            ),
            dyn_range_smooth: OnePoleSmoother::new(
                params.dynamic_range_db,
                params.param_smooth_ms,
                sr,
            ),
            dyn_gain_l_smooth: OnePoleSmoother::new(0.0, params.gain_smooth_ms, sr),
            dyn_gain_r_smooth: OnePoleSmoother::new(0.0, params.gain_smooth_ms, sr),
            mix_smooth: OnePoleSmoother::new(params.mix, params.param_smooth_ms, sr),
            out_trim_smooth: OnePoleSmoother::new(out_trim_lin, params.param_smooth_ms, sr),
            bypass_smooth: OnePoleSmoother::new(bypass_val, BYPASS_SMOOTH_MS, sr),
            last_det_db_l: MIN_DB_FLOOR,
            last_det_db_r: MIN_DB_FLOOR,
            last_dyn_db_l: 0.0,
            last_dyn_db_r: 0.0,
            last_total_db_l: params.static_gain_db,
            last_total_db_r: params.static_gain_db,
            peak_in: 0.0,
            peak_out: 0.0,
            processed_frames: 0,
        })
    }

    pub fn params(&self) -> &DynamicBellParams {
        &self.params
    }

    pub fn set_params(&mut self, params: DynamicBellParams) -> Result<(), DynamicBellError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        self.params = params;
        self.sc_coeffs = RbjBiquadCoeffs::bandpass_constant_peak(
            sr,
            params.sidechain_freq_hz,
            params.sidechain_q,
        );
        self.det_l
            .update_times(params.attack_ms, params.release_ms, sr);
        self.det_r
            .update_times(params.attack_ms, params.release_ms, sr);
        self.freq_smooth.set_time(params.param_smooth_ms, sr);
        self.q_smooth.set_time(params.param_smooth_ms, sr);
        self.static_gain_smooth.set_time(params.param_smooth_ms, sr);
        self.dyn_range_smooth.set_time(params.param_smooth_ms, sr);
        self.dyn_gain_l_smooth.set_time(params.gain_smooth_ms, sr);
        self.dyn_gain_r_smooth.set_time(params.gain_smooth_ms, sr);
        self.mix_smooth.set_time(params.param_smooth_ms, sr);
        self.out_trim_smooth.set_time(params.param_smooth_ms, sr);
        self.bypass_smooth.set_time(BYPASS_SMOOTH_MS, sr);

        self.freq_smooth.set_target(params.center_freq_hz);
        self.q_smooth.set_target(params.q_factor);
        self.static_gain_smooth.set_target(params.static_gain_db);
        self.dyn_range_smooth.set_target(params.dynamic_range_db);
        self.mix_smooth.set_target(params.mix);
        self.out_trim_smooth
            .set_target(db_to_linear(params.output_trim_db));
        self.bypass_smooth
            .set_target(if params.bypass { 1.0 } else { 0.0 });
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: DynamicBellPreset) -> Result<(), DynamicBellError> {
        let next = DynamicBellParams::from_preset(preset, self.params.sample_rate_hz);
        self.set_params(next)
    }

    pub fn snap_smoothing(&mut self) {
        self.freq_smooth.snap();
        self.q_smooth.snap();
        self.static_gain_smooth.snap();
        self.dyn_range_smooth.snap();
        self.dyn_gain_l_smooth.snap();
        self.dyn_gain_r_smooth.snap();
        self.mix_smooth.snap();
        self.out_trim_smooth.snap();
        self.bypass_smooth.snap();
        let effective_q_l = self.compute_effective_q(self.q_smooth.current, self.last_total_db_l);
        let effective_q_r = self.compute_effective_q(self.q_smooth.current, self.last_total_db_r);
        self.coeffs_l = RbjBiquadCoeffs::peaking_eq(
            self.params.sample_rate_hz,
            self.freq_smooth.current,
            effective_q_l,
            self.last_total_db_l,
        );
        self.coeffs_r = RbjBiquadCoeffs::peaking_eq(
            self.params.sample_rate_hz,
            self.freq_smooth.current,
            effective_q_r,
            self.last_total_db_r,
        );
    }

    pub fn reset(&mut self) {
        self.bell_l.reset();
        self.bell_r.reset();
        self.sc_bp_l.reset();
        self.sc_bp_r.reset();
        self.det_l.reset();
        self.det_r.reset();
        self.last_det_db_l = MIN_DB_FLOOR;
        self.last_det_db_r = MIN_DB_FLOOR;
        self.last_dyn_db_l = 0.0;
        self.last_dyn_db_r = 0.0;
        self.last_total_db_l = self.params.static_gain_db;
        self.last_total_db_r = self.params.static_gain_db;
        self.dyn_gain_l_smooth.target = 0.0;
        self.dyn_gain_r_smooth.target = 0.0;
        self.snap_smoothing();
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.processed_frames = 0;
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn current_coeffs_left(&self) -> RbjBiquadCoeffs {
        self.coeffs_l
    }

    pub fn current_coeffs_right(&self) -> RbjBiquadCoeffs {
        self.coeffs_r
    }

    pub fn sidechain_coeffs(&self) -> RbjBiquadCoeffs {
        self.sc_coeffs
    }

    pub fn process_sample_mono(&mut self, input: f64, sc_input: f64) -> f64 {
        let (out_l, _) = self.process_sample_stereo(input, input, sc_input, sc_input);
        out_l
    }

    pub fn process_sample_stereo(
        &mut self,
        in_l: f64,
        in_r: f64,
        sc_ext_l: f64,
        sc_ext_r: f64,
    ) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);
        let in_peak = max_f64(abs_f64(dry_l), abs_f64(dry_r));
        if in_peak > self.peak_in {
            self.peak_in = in_peak;
        }

        let sc_trim_lin = db_to_linear(self.params.sidechain_trim_db);
        let (raw_sc_l, raw_sc_r) = match self.params.sidechain_source {
            SidechainSource::Internal => (dry_l * sc_trim_lin, dry_r * sc_trim_lin),
            SidechainSource::External => (
                sanitize_sample(sc_ext_l) * sc_trim_lin,
                sanitize_sample(sc_ext_r) * sc_trim_lin,
            ),
        };

        let (proc_in_l, proc_in_r, det_in_l, det_in_r) = match self.params.stereo_mode {
            StereoMode::MidOnly => {
                let mid = 0.5 * (dry_l + dry_r);
                let side = 0.5 * (dry_l - dry_r);
                let sc_mid = 0.5 * (raw_sc_l + raw_sc_r);
                (mid, side, sc_mid, sc_mid)
            }
            StereoMode::SideOnly => {
                let mid = 0.5 * (dry_l + dry_r);
                let side = 0.5 * (dry_l - dry_r);
                let sc_side = 0.5 * (raw_sc_l - raw_sc_r);
                (mid, side, sc_side, sc_side)
            }
            StereoMode::DualMono | StereoMode::StereoLinked => (dry_l, dry_r, raw_sc_l, raw_sc_r),
        };

        let bp_l = self.sc_bp_l.process(det_in_l, &self.sc_coeffs);
        let bp_r = self.sc_bp_r.process(det_in_r, &self.sc_coeffs);

        let env_l = self.det_l.process(
            bp_l,
            self.params.detector_mode,
            self.params.hybrid_peak_blend,
        );
        let env_r = self.det_r.process(
            bp_r,
            self.params.detector_mode,
            self.params.hybrid_peak_blend,
        );

        let (eff_env_l, eff_env_r) = match self.params.stereo_mode {
            StereoMode::StereoLinked => {
                let linked = max_f64(env_l, env_r);
                let link = self.params.stereo_link;
                (
                    link * linked + (1.0 - link) * env_l,
                    link * linked + (1.0 - link) * env_r,
                )
            }
            StereoMode::MidOnly | StereoMode::SideOnly => {
                let shared = max_f64(env_l, env_r);
                (shared, shared)
            }
            StereoMode::DualMono => (env_l, env_r),
        };

        let det_db_l = linear_to_db(eff_env_l);
        let det_db_r = linear_to_db(eff_env_r);
        self.last_det_db_l = det_db_l;
        self.last_det_db_r = det_db_r;

        let cur_freq = self.freq_smooth.next();
        let cur_q = self.q_smooth.next();
        let cur_static_db = self.static_gain_smooth.next();
        let cur_dyn_range_db = self.dyn_range_smooth.next();
        let cur_mix = self.mix_smooth.next();
        let cur_trim = self.out_trim_smooth.next();
        let cur_bypass = self.bypass_smooth.next();

        let target_dyn_l = compute_dynamic_gain_db(
            det_db_l,
            self.params.threshold_db,
            self.params.ratio,
            self.params.knee_width_db,
            cur_dyn_range_db,
            self.params.dynamic_mode,
        );
        let target_dyn_r = compute_dynamic_gain_db(
            det_db_r,
            self.params.threshold_db,
            self.params.ratio,
            self.params.knee_width_db,
            cur_dyn_range_db,
            self.params.dynamic_mode,
        );

        self.dyn_gain_l_smooth.set_target(target_dyn_l);
        self.dyn_gain_r_smooth.set_target(target_dyn_r);
        let smooth_dyn_l = self.dyn_gain_l_smooth.next();
        let smooth_dyn_r = self.dyn_gain_r_smooth.next();

        let total_db_l = clamp_f64(
            cur_static_db + smooth_dyn_l,
            self.params.min_gain_db,
            self.params.max_gain_db,
        );
        let total_db_r = clamp_f64(
            cur_static_db + smooth_dyn_r,
            self.params.min_gain_db,
            self.params.max_gain_db,
        );
        self.last_dyn_db_l = smooth_dyn_l;
        self.last_dyn_db_r = smooth_dyn_r;
        self.last_total_db_l = total_db_l;
        self.last_total_db_r = total_db_r;

        let eff_q_l = self.compute_effective_q(cur_q, total_db_l);
        let eff_q_r = self.compute_effective_q(cur_q, total_db_r);
        self.coeffs_l =
            RbjBiquadCoeffs::peaking_eq(self.params.sample_rate_hz, cur_freq, eff_q_l, total_db_l);
        self.coeffs_r =
            RbjBiquadCoeffs::peaking_eq(self.params.sample_rate_hz, cur_freq, eff_q_r, total_db_r);

        let (wet_l, wet_r) = match self.params.stereo_mode {
            StereoMode::MidOnly => {
                let proc_mid = self.bell_l.process(proc_in_l, &self.coeffs_l);
                (proc_mid + proc_in_r, proc_mid - proc_in_r)
            }
            StereoMode::SideOnly => {
                let proc_side = self.bell_r.process(proc_in_r, &self.coeffs_r);
                (proc_in_l + proc_side, proc_in_l - proc_side)
            }
            StereoMode::DualMono | StereoMode::StereoLinked => (
                self.bell_l.process(proc_in_l, &self.coeffs_l),
                self.bell_r.process(proc_in_r, &self.coeffs_r),
            ),
        };

        let (out_l, out_r) = if self.params.sidechain_listen {
            (bp_l, bp_r)
        } else {
            let mixed_l = (dry_l * (1.0 - cur_mix) + wet_l * cur_mix) * cur_trim;
            let mixed_r = (dry_r * (1.0 - cur_mix) + wet_r * cur_mix) * cur_trim;
            (
                mixed_l * (1.0 - cur_bypass) + dry_l * cur_bypass,
                mixed_r * (1.0 - cur_bypass) + dry_r * cur_bypass,
            )
        };

        let safe_l = flush_denormal(out_l);
        let safe_r = flush_denormal(out_r);
        let out_peak = max_f64(abs_f64(safe_l), abs_f64(safe_r));
        if out_peak > self.peak_out {
            self.peak_out = out_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        (safe_l, safe_r)
    }

    pub fn process_block_stereo(
        &mut self,
        out_l: &mut [f64],
        out_r: &mut [f64],
        in_l: &[f64],
        in_r: &[f64],
        sc_ext_l: &[f64],
        sc_ext_r: &[f64],
    ) -> usize {
        let len = min_usize(
            min_usize(out_l.len(), out_r.len()),
            min_usize(in_l.len(), in_r.len()),
        );
        let mut idx = 0;
        while idx < len {
            let sc_l = if idx < sc_ext_l.len() {
                sc_ext_l[idx]
            } else {
                in_l[idx]
            };
            let sc_r = if idx < sc_ext_r.len() {
                sc_ext_r[idx]
            } else {
                in_r[idx]
            };
            let (yl, yr) = self.process_sample_stereo(in_l[idx], in_r[idx], sc_l, sc_r);
            out_l[idx] = yl;
            out_r[idx] = yr;
            idx += 1;
        }
        len
    }

    pub fn process_block_internal_stereo(&mut self, left: &mut [f64], right: &mut [f64]) -> usize {
        let len = min_usize(left.len(), right.len());
        let mut idx = 0;
        while idx < len {
            let in_l = left[idx];
            let in_r = right[idx];
            let (yl, yr) = self.process_sample_stereo(in_l, in_r, in_l, in_r);
            left[idx] = yl;
            right[idx] = yr;
            idx += 1;
        }
        len
    }

    pub fn telemetry(&self) -> DynamicBellTelemetry {
        DynamicBellTelemetry {
            detector_level_db_l: self.last_det_db_l,
            detector_level_db_r: self.last_det_db_r,
            dynamic_gain_db_l: self.last_dyn_db_l,
            dynamic_gain_db_r: self.last_dyn_db_r,
            total_bell_gain_db_l: self.last_total_db_l,
            total_bell_gain_db_r: self.last_total_db_r,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            processed_frames: self.processed_frames,
            state_digest: self.state_digest(),
        }
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_mix_u64(hash, self.processed_frames);
        hash = fnv_mix_f64(hash, self.last_det_db_l);
        hash = fnv_mix_f64(hash, self.last_det_db_r);
        hash = fnv_mix_f64(hash, self.last_dyn_db_l);
        hash = fnv_mix_f64(hash, self.last_dyn_db_r);
        hash = fnv_mix_f64(hash, self.last_total_db_l);
        hash = fnv_mix_f64(hash, self.last_total_db_r);
        hash = fnv_mix_f64(hash, self.bell_l.z1);
        hash = fnv_mix_f64(hash, self.bell_l.z2);
        hash = fnv_mix_f64(hash, self.bell_r.z1);
        hash = fnv_mix_f64(hash, self.bell_r.z2);
        hash = fnv_mix_u8(hash, self.params.dynamic_mode.code());
        hash = fnv_mix_u8(hash, self.params.detector_mode.code());
        hash = fnv_mix_u8(hash, self.params.sidechain_source.code());
        hash = fnv_mix_u8(hash, self.params.stereo_mode.code());
        hash
    }

    fn compute_effective_q(&self, base_q: f64, total_gain_db: f64) -> f64 {
        if !self.params.auto_q_couple {
            return clamp_f64(base_q, MIN_Q, MAX_Q);
        }
        let scale = 1.0 + abs_f64(total_gain_db) * 0.025;
        clamp_f64(base_q * scale, MIN_Q, MAX_Q)
    }
}

pub fn compute_dynamic_gain_db(
    detector_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    dynamic_range_db: f64,
    mode: DynamicMode,
) -> f64 {
    if !detector_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || !knee_width_db.is_finite()
        || !dynamic_range_db.is_finite()
    {
        return 0.0;
    }
    let safe_ratio = clamp_f64(ratio, MIN_RATIO, MAX_RATIO);
    let safe_knee = clamp_f64(knee_width_db, MIN_KNEE_DB, MAX_KNEE_DB);
    let slope = 1.0 - 1.0 / safe_ratio;
    let diff = detector_db - threshold_db;

    let overshoot_db = if safe_knee <= 1.0e-6 {
        if diff > 0.0 { diff } else { 0.0 }
    } else if 2.0 * diff <= -safe_knee {
        0.0
    } else if 2.0 * diff >= safe_knee {
        diff
    } else {
        let t = diff + 0.5 * safe_knee;
        (t * t) / (2.0 * safe_knee)
    };

    let amount_db = overshoot_db * slope;
    match mode {
        DynamicMode::Compress => {
            if dynamic_range_db >= 0.0 {
                0.0
            } else {
                clamp_f64(-amount_db, dynamic_range_db, 0.0)
            }
        }
        DynamicMode::Expand => {
            if dynamic_range_db <= 0.0 {
                0.0
            } else {
                clamp_f64(amount_db, 0.0, dynamic_range_db)
            }
        }
        DynamicMode::Bidirectional => {
            if dynamic_range_db < 0.0 {
                clamp_f64(-amount_db, dynamic_range_db, 0.0)
            } else if dynamic_range_db > 0.0 {
                clamp_f64(amount_db, 0.0, dynamic_range_db)
            } else {
                0.0
            }
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    if db <= MIN_DB_FLOOR {
        return 0.0;
    }
    pow10_f64(clamp_f64(db, MIN_DB_FLOOR, 60.0) / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_LEVEL {
        return MIN_DB_FLOOR;
    }
    20.0 * log10_f64(linear)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0e-6 {
        return 0.0;
    }
    clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999999)
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    flush_denormal(x)
}

fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn min_usize(a: usize, b: usize) -> usize {
    if a <= b { a } else { b }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = (x as i64) as f64;
    if x < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

fn round_f64(x: f64) -> f64 {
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
    let guess_bits = (bits >> 1) + 0x1ff8000000000000;
    let mut y = f64::from_bits(guess_bits);
    let mut iter = 0;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = round_f64(x / LN_2);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let k = k_f as i32;
    let mut scale_exp = k + 1023;
    if scale_exp <= 0 {
        return 0.0;
    }
    if scale_exp >= 2047 {
        scale_exp = 2046;
    }
    let pow2 = f64::from_bits((scale_exp as u64) << 52);
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return MIN_DB_FLOOR;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = bits & 0x000f_ffff_ffff_ffff;
    let mut exp = exp_bits - 1023;
    let mut m = f64::from_bits((1023_u64 << 52) | mant_bits);
    if m > 1.4142135623730951 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut k = 0;
    while k < 12 {
        sum += pow_t / ((2 * k + 1) as f64);
        pow_t *= t2;
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let k = round_f64(x / TAU);
    let mut r = x - k * TAU;
    let mut quadrant = 0_i32;
    while r > QUARTER_PI {
        r -= HALF_PI;
        quadrant += 1;
    }
    while r < -QUARTER_PI {
        r += HALF_PI;
        quadrant -= 1;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 / 6.0
                * (1.0
                    - r2 / 20.0
                        * (1.0
                            - r2 / 42.0
                                * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0 * (1.0 - r2 / 156.0))))));
    let c = 1.0
        - r2 / 2.0
            * (1.0
                - r2 / 12.0
                    * (1.0
                        - r2 / 30.0 * (1.0 - r2 / 56.0 * (1.0 - r2 / 90.0 * (1.0 - r2 / 132.0)))));
    let q = ((quadrant % 4) + 4) % 4;
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn fnv_mix_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= byte as u64;
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash = fnv_mix_u8(hash, bytes[i]);
        i += 1;
    }
    hash
}

fn fnv_mix_f64(hash: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0 } else { value };
    fnv_mix_u64(hash, canonical.to_bits())
}

#[cfg(test)]
mod tests;
