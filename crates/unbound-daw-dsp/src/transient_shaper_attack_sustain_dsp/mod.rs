use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_FAST_ATTACK_MS: f64 = 0.05;
const MAX_FAST_ATTACK_MS: f64 = 50.0;
const MIN_FAST_RELEASE_MS: f64 = 1.0;
const MAX_FAST_RELEASE_MS: f64 = 500.0;
const MIN_SLOW_ATTACK_MS: f64 = 2.0;
const MAX_SLOW_ATTACK_MS: f64 = 250.0;
const MIN_SLOW_RELEASE_MS: f64 = 20.0;
const MAX_SLOW_RELEASE_MS: f64 = 2_000.0;
const MIN_SENSITIVITY: f64 = 0.1;
const MAX_SENSITIVITY: f64 = 8.0;
const MIN_HIGHPASS_HZ: f64 = 20.0;
const MAX_HIGHPASS_HZ: f64 = 1_000.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 100.0;
const MIN_SOFT_CLIP_DRIVE: f64 = 0.5;
const MAX_SOFT_CLIP_DRIVE: f64 = 6.0;
const ENV_FLOOR: f64 = 1.0e-9;
const DENORMAL_EPS: f64 = 1.0e-24;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const PI_F64: f64 = 3.141_592_653_589_793;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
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
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_EPS {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_f64(value: f64, sanitized_count: &mut u64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    }
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut x = value;
    if x < 1.0 {
        x = 1.0;
    }
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (x + value / x);
        if abs_f64(next - x) <= 1.0e-15 * max_f64(1.0, x) {
            return next;
        }
        x = next;
        i += 1;
    }
    x
}

#[inline]
fn exp_f64(value: f64) -> f64 {
    let x = clamp_f64(value, -80.0, 80.0);
    let ln2 = 0.693_147_180_559_945_3;
    let scaled = x / ln2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * ln2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    if k >= 0 {
        let mut factor = 1.0;
        let mut n = k;
        while n > 0 {
            factor *= 2.0;
            n -= 1;
        }
        poly * factor
    } else {
        let mut factor = 1.0;
        let mut n = -k;
        while n > 0 {
            factor *= 0.5;
            n -= 1;
        }
        poly * factor
    }
}

#[inline]
fn tanh_f64(value: f64) -> f64 {
    if value > 10.0 {
        return 1.0;
    }
    if value < -10.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * value);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

#[inline]
fn one_pole_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    let clamped_ms = max_f64(time_ms, 0.001);
    let samples = clamped_ms * 0.001 * sample_rate;
    clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999_999)
}

#[inline]
fn fnv_u64(hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut h = hash;
    let mut idx = 0;
    while idx < bytes.len() {
        h ^= u64::from(bytes[idx]);
        h = h.wrapping_mul(FNV_PRIME);
        idx += 1;
    }
    h
}

#[inline]
fn fnv_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_u64(hash, normalized.to_bits())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidFastAttackTime,
    InvalidFastReleaseTime,
    InvalidSlowAttackTime,
    InvalidSlowReleaseTime,
    SlowEnvelopeNotSlower,
    InvalidSensitivity,
    InvalidMix,
    InvalidOutputTrim,
    InvalidStereoLink,
    InvalidSmoothingTime,
    InvalidDetectorHighpass,
    InvalidSoftClipDrive,
    BufferLengthMismatch,
}

impl TransientShaperError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidAttackGain => "起音增益必须在 -24 dB 至 +24 dB 之间且为有限值",
            Self::InvalidSustainGain => "延音增益必须在 -24 dB 至 +24 dB 之间且为有限值",
            Self::InvalidFastAttackTime => "快包络起音时间必须在 0.05 ms 至 50 ms 之间",
            Self::InvalidFastReleaseTime => "快包络释放时间必须在 1 ms 至 500 ms 之间",
            Self::InvalidSlowAttackTime => "慢包络起音时间必须在 2 ms 至 250 ms 之间",
            Self::InvalidSlowReleaseTime => "慢包络释放时间必须在 20 ms 至 2000 ms 之间",
            Self::SlowEnvelopeNotSlower => "慢包络起音与释放时间必须大于对应的快包络时间",
            Self::InvalidSensitivity => "瞬态灵敏度必须在 0.1 至 8.0 之间且为有限值",
            Self::InvalidMix => "干湿比必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidOutputTrim => "输出微调增益必须在 -24 dB 至 +24 dB 之间且为有限值",
            Self::InvalidStereoLink => "立体声联动系数必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidSmoothingTime => "参数平滑时间必须在 0 ms 至 100 ms 之间且为有限值",
            Self::InvalidDetectorHighpass => "检测侧链高通截止频率必须在 20 Hz 至 1000 Hz 之间",
            Self::InvalidSoftClipDrive => "软削波驱动系数必须在 0.5 至 6.0 之间且为有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TransientShaperError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid,
}

impl DetectionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测",
            Self::Hybrid => "混合检测",
        }
    }

    fn code(self) -> u64 {
        match self {
            Self::Peak => 1,
            Self::Rms => 2,
            Self::Hybrid => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelTopology {
    DualMono,
    StereoLinked,
    MidSide,
}

impl ChannelTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DualMono => "双单声道",
            Self::StereoLinked => "立体声联动",
            Self::MidSide => "中侧独立",
        }
    }

    fn code(self) -> u64 {
        match self {
            Self::DualMono => 1,
            Self::StereoLinked => 2,
            Self::MidSide => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaperLaw {
    DifferentialLinear,
    SoftExpander,
    PunchyDb,
}

impl ShaperLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DifferentialLinear => "差分线性",
            Self::SoftExpander => "柔和扩展",
            Self::PunchyDb => "冲击分贝",
        }
    }

    fn code(self) -> u64 {
        match self {
            Self::DifferentialLinear => 1,
            Self::SoftExpander => 2,
            Self::PunchyDb => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputProtection {
    Off,
    SoftClip,
    HardClip,
}

impl OutputProtection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭保护",
            Self::SoftClip => "软削波保护",
            Self::HardClip => "硬限幅保护",
        }
    }

    fn code(self) -> u64 {
        match self {
            Self::Off => 0,
            Self::SoftClip => 1,
            Self::HardClip => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransientPreset {
    Neutral,
    DrumPunch,
    SnareCrack,
    TightRoom,
    SustainGlue,
    AcousticSnap,
}

impl TransientPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Neutral => "中性直通",
            Self::DrumPunch => "鼓组冲击",
            Self::SnareCrack => "军鼓脆击",
            Self::TightRoom => "紧致房混",
            Self::SustainGlue => "延音粘合",
            Self::AcousticSnap => "原声拨弦",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientShaperConfig {
    pub attack_gain_db: f64,
    pub sustain_gain_db: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_attack_ms: f64,
    pub slow_release_ms: f64,
    pub sensitivity: f64,
    pub detector_highpass_hz: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub soft_clip_drive: f64,
    pub detection_mode: DetectionMode,
    pub topology: ChannelTopology,
    pub law: ShaperLaw,
    pub protection: OutputProtection,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            fast_attack_ms: 0.8,
            fast_release_ms: 25.0,
            slow_attack_ms: 22.0,
            slow_release_ms: 180.0,
            sensitivity: 1.5,
            detector_highpass_hz: 60.0,
            stereo_link: 1.0,
            mix: 1.0,
            output_trim_db: 0.0,
            smoothing_ms: 5.0,
            soft_clip_drive: 1.0,
            detection_mode: DetectionMode::Hybrid,
            topology: ChannelTopology::StereoLinked,
            law: ShaperLaw::PunchyDb,
            protection: OutputProtection::SoftClip,
        }
    }
}

impl TransientShaperConfig {
    pub fn from_preset(preset: TransientPreset) -> Self {
        let mut cfg = Self::default();
        match preset {
            TransientPreset::Neutral => {}
            TransientPreset::DrumPunch => {
                cfg.attack_gain_db = 6.0;
                cfg.sustain_gain_db = -3.0;
                cfg.fast_attack_ms = 0.5;
                cfg.fast_release_ms = 20.0;
                cfg.slow_attack_ms = 18.0;
                cfg.slow_release_ms = 160.0;
                cfg.sensitivity = 2.2;
                cfg.detector_highpass_hz = 80.0;
                cfg.law = ShaperLaw::PunchyDb;
            }
            TransientPreset::SnareCrack => {
                cfg.attack_gain_db = 9.0;
                cfg.sustain_gain_db = -5.0;
                cfg.fast_attack_ms = 0.35;
                cfg.fast_release_ms = 16.0;
                cfg.slow_attack_ms = 14.0;
                cfg.slow_release_ms = 140.0;
                cfg.sensitivity = 2.8;
                cfg.detector_highpass_hz = 160.0;
                cfg.detection_mode = DetectionMode::Peak;
                cfg.law = ShaperLaw::PunchyDb;
            }
            TransientPreset::TightRoom => {
                cfg.attack_gain_db = -2.0;
                cfg.sustain_gain_db = -10.0;
                cfg.fast_attack_ms = 1.0;
                cfg.fast_release_ms = 30.0;
                cfg.slow_attack_ms = 28.0;
                cfg.slow_release_ms = 280.0;
                cfg.sensitivity = 1.8;
                cfg.detector_highpass_hz = 100.0;
                cfg.detection_mode = DetectionMode::Rms;
                cfg.law = ShaperLaw::SoftExpander;
            }
            TransientPreset::SustainGlue => {
                cfg.attack_gain_db = -4.0;
                cfg.sustain_gain_db = 6.0;
                cfg.fast_attack_ms = 1.2;
                cfg.fast_release_ms = 40.0;
                cfg.slow_attack_ms = 30.0;
                cfg.slow_release_ms = 260.0;
                cfg.sensitivity = 1.6;
                cfg.detector_highpass_hz = 70.0;
                cfg.detection_mode = DetectionMode::Rms;
                cfg.law = ShaperLaw::DifferentialLinear;
            }
            TransientPreset::AcousticSnap => {
                cfg.attack_gain_db = 5.0;
                cfg.sustain_gain_db = 2.0;
                cfg.fast_attack_ms = 0.6;
                cfg.fast_release_ms = 24.0;
                cfg.slow_attack_ms = 20.0;
                cfg.slow_release_ms = 200.0;
                cfg.sensitivity = 2.0;
                cfg.detector_highpass_hz = 120.0;
                cfg.topology = ChannelTopology::MidSide;
                cfg.law = ShaperLaw::SoftExpander;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !self.attack_gain_db.is_finite()
            || self.attack_gain_db < MIN_GAIN_DB
            || self.attack_gain_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !self.sustain_gain_db.is_finite()
            || self.sustain_gain_db < MIN_GAIN_DB
            || self.sustain_gain_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !self.fast_attack_ms.is_finite()
            || self.fast_attack_ms < MIN_FAST_ATTACK_MS
            || self.fast_attack_ms > MAX_FAST_ATTACK_MS
        {
            return Err(TransientShaperError::InvalidFastAttackTime);
        }
        if !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
        {
            return Err(TransientShaperError::InvalidFastReleaseTime);
        }
        if !self.slow_attack_ms.is_finite()
            || self.slow_attack_ms < MIN_SLOW_ATTACK_MS
            || self.slow_attack_ms > MAX_SLOW_ATTACK_MS
        {
            return Err(TransientShaperError::InvalidSlowAttackTime);
        }
        if !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(TransientShaperError::InvalidSlowReleaseTime);
        }
        if self.slow_attack_ms <= self.fast_attack_ms
            || self.slow_release_ms <= self.fast_release_ms
        {
            return Err(TransientShaperError::SlowEnvelopeNotSlower);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !self.detector_highpass_hz.is_finite()
            || self.detector_highpass_hz < MIN_HIGHPASS_HZ
            || self.detector_highpass_hz > MAX_HIGHPASS_HZ
        {
            return Err(TransientShaperError::InvalidDetectorHighpass);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TransientShaperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidOutputTrim);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TransientShaperError::InvalidSmoothingTime);
        }
        if !self.soft_clip_drive.is_finite()
            || self.soft_clip_drive < MIN_SOFT_CLIP_DRIVE
            || self.soft_clip_drive > MAX_SOFT_CLIP_DRIVE
        {
            return Err(TransientShaperError::InvalidSoftClipDrive);
        }
        Ok(())
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET;
        h = fnv_f64(h, self.attack_gain_db);
        h = fnv_f64(h, self.sustain_gain_db);
        h = fnv_f64(h, self.fast_attack_ms);
        h = fnv_f64(h, self.fast_release_ms);
        h = fnv_f64(h, self.slow_attack_ms);
        h = fnv_f64(h, self.slow_release_ms);
        h = fnv_f64(h, self.sensitivity);
        h = fnv_f64(h, self.detector_highpass_hz);
        h = fnv_f64(h, self.stereo_link);
        h = fnv_f64(h, self.mix);
        h = fnv_f64(h, self.output_trim_db);
        h = fnv_f64(h, self.smoothing_ms);
        h = fnv_f64(h, self.soft_clip_drive);
        h = fnv_u64(h, self.detection_mode.code());
        h = fnv_u64(h, self.topology.code());
        h = fnv_u64(h, self.law.code());
        h = fnv_u64(h, self.protection.code());
        h
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DetectorHighpass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DetectorHighpass {
    fn new(cutoff_hz: f64, sample_rate: f64) -> Self {
        let mut filter = Self {
            coeff: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        filter.update(cutoff_hz, sample_rate);
        filter
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate: f64) {
        let omega = 2.0 * PI_F64 * cutoff_hz / sample_rate;
        self.coeff = clamp_f64(exp_f64(-omega), 0.0, 0.999_99);
    }

    fn process(&mut self, sample: f64) -> f64 {
        let out = self.coeff * (self.prev_out + sample - self.prev_in);
        let clean = flush_denormal(out);
        self.prev_in = sample;
        self.prev_out = clean;
        clean
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn digest(&self, hash: u64) -> u64 {
        let h = fnv_f64(hash, self.prev_in);
        fnv_f64(h, self.prev_out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DualEnvelopeFollower {
    fast_env: f64,
    slow_env: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    slow_attack_coeff: f64,
    slow_release_coeff: f64,
    fast_msq: f64,
    slow_msq: f64,
}

impl DualEnvelopeFollower {
    fn new(cfg: &TransientShaperConfig, sample_rate: f64) -> Self {
        let mut follower = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            fast_attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            slow_attack_coeff: 0.0,
            slow_release_coeff: 0.0,
            fast_msq: 0.0,
            slow_msq: 0.0,
        };
        follower.update_coeffs(cfg, sample_rate);
        follower
    }

    fn update_coeffs(&mut self, cfg: &TransientShaperConfig, sample_rate: f64) {
        self.fast_attack_coeff = one_pole_coeff(cfg.fast_attack_ms, sample_rate);
        self.fast_release_coeff = one_pole_coeff(cfg.fast_release_ms, sample_rate);
        self.slow_attack_coeff = one_pole_coeff(cfg.slow_attack_ms, sample_rate);
        self.slow_release_coeff = one_pole_coeff(cfg.slow_release_ms, sample_rate);
    }

    fn step_peak(&mut self, abs_sample: f64) -> (f64, f64) {
        let fast_c = if abs_sample > self.fast_env {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_c = if abs_sample > self.slow_env {
            self.slow_attack_coeff
        } else {
            self.slow_release_coeff
        };
        self.fast_env = flush_denormal(fast_c * self.fast_env + (1.0 - fast_c) * abs_sample);
        self.slow_env = flush_denormal(slow_c * self.slow_env + (1.0 - slow_c) * abs_sample);
        (self.fast_env, self.slow_env)
    }

    fn step_rms(&mut self, abs_sample: f64) -> (f64, f64) {
        let sq = abs_sample * abs_sample;
        let fast_c = if sq > self.fast_msq {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        let slow_c = if sq > self.slow_msq {
            self.slow_attack_coeff
        } else {
            self.slow_release_coeff
        };
        self.fast_msq = flush_denormal(fast_c * self.fast_msq + (1.0 - fast_c) * sq);
        self.slow_msq = flush_denormal(slow_c * self.slow_msq + (1.0 - slow_c) * sq);
        (sqrt_f64(self.fast_msq), sqrt_f64(self.slow_msq))
    }

    fn process(&mut self, sample: f64, mode: DetectionMode) -> (f64, f64) {
        let abs_sample = abs_f64(sample);
        match mode {
            DetectionMode::Peak => self.step_peak(abs_sample),
            DetectionMode::Rms => self.step_rms(abs_sample),
            DetectionMode::Hybrid => {
                let (fp, sp) = self.step_peak(abs_sample);
                let (fr, sr) = self.step_rms(abs_sample);
                (0.55 * fp + 0.45 * fr, 0.55 * sp + 0.45 * sr)
            }
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.fast_msq = 0.0;
        self.slow_msq = 0.0;
    }

    fn digest(&self, hash: u64) -> u64 {
        let mut h = hash;
        h = fnv_f64(h, self.fast_env);
        h = fnv_f64(h, self.slow_env);
        h = fnv_f64(h, self.fast_msq);
        fnv_f64(h, self.slow_msq)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(value: f64, smoothing_ms: f64, sample_rate: f64) -> Self {
        let coeff = if smoothing_ms <= 0.0 {
            0.0
        } else {
            one_pole_coeff(smoothing_ms, sample_rate)
        };
        Self {
            current: value,
            target: value,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn update_coeff(&mut self, smoothing_ms: f64, sample_rate: f64) {
        self.coeff = if smoothing_ms <= 0.0 {
            0.0
        } else {
            one_pole_coeff(smoothing_ms, sample_rate)
        };
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        if self.coeff <= 0.0 {
            self.current = self.target;
            return self.current;
        }
        self.current = flush_denormal(self.coeff * self.current + (1.0 - self.coeff) * self.target);
        if abs_f64(self.target - self.current) < 1.0e-12 {
            self.current = self.target;
        }
        self.current
    }

    fn digest(&self, hash: u64) -> u64 {
        let h = fnv_f64(hash, self.current);
        fnv_f64(h, self.target)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientShaperTelemetry {
    pub frames_processed: u64,
    pub peak_attack_gain_db: f64,
    pub min_attack_gain_db: f64,
    pub peak_sustain_gain_db: f64,
    pub min_sustain_gain_db: f64,
    pub max_differential_abs: f64,
    pub output_peak_abs: f64,
    pub sanitized_non_finite_count: u64,
    pub protection_clamp_count: u64,
}

impl Default for TransientShaperTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            peak_attack_gain_db: 0.0,
            min_attack_gain_db: 0.0,
            peak_sustain_gain_db: 0.0,
            min_sustain_gain_db: 0.0,
            max_differential_abs: 0.0,
            output_peak_abs: 0.0,
            sanitized_non_finite_count: 0,
            protection_clamp_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientShaperProcessor {
    sample_rate: f64,
    config: TransientShaperConfig,
    hp_left: DetectorHighpass,
    hp_right: DetectorHighpass,
    env_left: DualEnvelopeFollower,
    env_right: DualEnvelopeFollower,
    attack_db_smoother: ParamSmoother,
    sustain_db_smoother: ParamSmoother,
    sensitivity_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    trim_linear_smoother: ParamSmoother,
    link_smoother: ParamSmoother,
    bypass_smoother: ParamSmoother,
    bypassed: bool,
    delta_listen: bool,
    telemetry: TransientShaperTelemetry,
}

impl TransientShaperProcessor {
    pub fn new(
        sample_rate: f64,
        config: TransientShaperConfig,
    ) -> Result<Self, TransientShaperError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        config.validate()?;
        let trim_linear = db_to_linear(config.output_trim_db);
        Ok(Self {
            sample_rate,
            config,
            hp_left: DetectorHighpass::new(config.detector_highpass_hz, sample_rate),
            hp_right: DetectorHighpass::new(config.detector_highpass_hz, sample_rate),
            env_left: DualEnvelopeFollower::new(&config, sample_rate),
            env_right: DualEnvelopeFollower::new(&config, sample_rate),
            attack_db_smoother: ParamSmoother::new(
                config.attack_gain_db,
                config.smoothing_ms,
                sample_rate,
            ),
            sustain_db_smoother: ParamSmoother::new(
                config.sustain_gain_db,
                config.smoothing_ms,
                sample_rate,
            ),
            sensitivity_smoother: ParamSmoother::new(
                config.sensitivity,
                config.smoothing_ms,
                sample_rate,
            ),
            mix_smoother: ParamSmoother::new(config.mix, config.smoothing_ms, sample_rate),
            trim_linear_smoother: ParamSmoother::new(trim_linear, config.smoothing_ms, sample_rate),
            link_smoother: ParamSmoother::new(config.stereo_link, config.smoothing_ms, sample_rate),
            bypass_smoother: ParamSmoother::new(
                1.0,
                max_f64(config.smoothing_ms, 2.0),
                sample_rate,
            ),
            bypassed: false,
            delta_listen: false,
            telemetry: TransientShaperTelemetry::default(),
        })
    }

    pub fn with_preset(
        sample_rate: f64,
        preset: TransientPreset,
    ) -> Result<Self, TransientShaperError> {
        Self::new(sample_rate, TransientShaperConfig::from_preset(preset))
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn is_delta_listen(&self) -> bool {
        self.delta_listen
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn set_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.config = config;
        self.hp_left
            .update(config.detector_highpass_hz, self.sample_rate);
        self.hp_right
            .update(config.detector_highpass_hz, self.sample_rate);
        self.env_left.update_coeffs(&config, self.sample_rate);
        self.env_right.update_coeffs(&config, self.sample_rate);
        self.attack_db_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.sustain_db_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.sensitivity_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.mix_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.trim_linear_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.link_smoother
            .update_coeff(config.smoothing_ms, self.sample_rate);
        self.bypass_smoother
            .update_coeff(max_f64(config.smoothing_ms, 2.0), self.sample_rate);
        self.attack_db_smoother.set_target(config.attack_gain_db);
        self.sustain_db_smoother.set_target(config.sustain_gain_db);
        self.sensitivity_smoother.set_target(config.sensitivity);
        self.mix_smoother.set_target(config.mix);
        self.trim_linear_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.link_smoother.set_target(config.stereo_link);
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), TransientShaperError> {
        if !sample_rate.is_finite()
            || sample_rate < MIN_SAMPLE_RATE
            || sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        self.sample_rate = sample_rate;
        let cfg = self.config;
        self.hp_left.update(cfg.detector_highpass_hz, sample_rate);
        self.hp_right.update(cfg.detector_highpass_hz, sample_rate);
        self.env_left.update_coeffs(&cfg, sample_rate);
        self.env_right.update_coeffs(&cfg, sample_rate);
        self.attack_db_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.sustain_db_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.sensitivity_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.mix_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.trim_linear_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.link_smoother
            .update_coeff(cfg.smoothing_ms, sample_rate);
        self.bypass_smoother
            .update_coeff(max_f64(cfg.smoothing_ms, 2.0), sample_rate);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
        self.bypass_smoother
            .set_target(if bypassed { 0.0 } else { 1.0 });
    }

    pub fn set_delta_listen(&mut self, enabled: bool) {
        self.delta_listen = enabled;
    }

    pub fn snap_smoothing(&mut self) {
        self.attack_db_smoother.snap();
        self.sustain_db_smoother.snap();
        self.sensitivity_smoother.snap();
        self.mix_smoother.snap();
        self.trim_linear_smoother.snap();
        self.link_smoother.snap();
        self.bypass_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.hp_left.reset();
        self.hp_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.snap_smoothing();
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = FNV_OFFSET;
        h = fnv_f64(h, self.sample_rate);
        h = fnv_u64(h, self.config.digest_fnv1a64());
        h = self.hp_left.digest(h);
        h = self.hp_right.digest(h);
        h = self.env_left.digest(h);
        h = self.env_right.digest(h);
        h = self.attack_db_smoother.digest(h);
        h = self.sustain_db_smoother.digest(h);
        h = self.sensitivity_smoother.digest(h);
        h = self.mix_smoother.digest(h);
        h = self.trim_linear_smoother.digest(h);
        h = self.link_smoother.digest(h);
        h = self.bypass_smoother.digest(h);
        h = fnv_u64(h, u64::from(self.bypassed));
        h = fnv_u64(h, u64::from(self.delta_listen));
        h
    }

    fn compute_gains(
        &mut self,
        fast_env: f64,
        slow_env: f64,
        attack_db: f64,
        sustain_db: f64,
        sensitivity: f64,
    ) -> f64 {
        let denom = max_f64(max_f64(fast_env, slow_env), ENV_FLOOR);
        let raw_diff = (fast_env - slow_env) / denom;
        let scaled = raw_diff * sensitivity;
        let abs_diff = abs_f64(raw_diff);
        if abs_diff > self.telemetry.max_differential_abs {
            self.telemetry.max_differential_abs = abs_diff;
        }
        let (attack_factor, sustain_factor) = match self.config.law {
            ShaperLaw::DifferentialLinear => {
                (clamp_f64(scaled, 0.0, 1.0), clamp_f64(-scaled, 0.0, 1.0))
            }
            ShaperLaw::SoftExpander => {
                let pos = max_f64(scaled, 0.0);
                let neg = max_f64(-scaled, 0.0);
                (tanh_f64(pos * 1.35), tanh_f64(neg * 1.35))
            }
            ShaperLaw::PunchyDb => {
                let pos = clamp_f64(scaled, 0.0, 1.5);
                let neg = clamp_f64(-scaled, 0.0, 1.5);
                let a = 1.0 - exp_f64(-pos * 1.8);
                let s = 1.0 - exp_f64(-neg * 1.8);
                (a, s)
            }
        };
        let a_db = attack_db * attack_factor;
        let s_db = sustain_db * sustain_factor;
        if a_db > self.telemetry.peak_attack_gain_db {
            self.telemetry.peak_attack_gain_db = a_db;
        }
        if a_db < self.telemetry.min_attack_gain_db {
            self.telemetry.min_attack_gain_db = a_db;
        }
        if s_db > self.telemetry.peak_sustain_gain_db {
            self.telemetry.peak_sustain_gain_db = s_db;
        }
        if s_db < self.telemetry.min_sustain_gain_db {
            self.telemetry.min_sustain_gain_db = s_db;
        }
        let total_db = clamp_f64(a_db + s_db, -36.0, 36.0);
        db_to_linear(total_db)
    }

    fn apply_protection(&mut self, sample: f64) -> f64 {
        match self.config.protection {
            OutputProtection::Off => sample,
            OutputProtection::SoftClip => {
                let drive = self.config.soft_clip_drive;
                if abs_f64(sample) > 0.999_999 {
                    self.telemetry.protection_clamp_count =
                        self.telemetry.protection_clamp_count.saturating_add(1);
                }
                let norm = max_f64(tanh_f64(drive), 1.0e-6);
                tanh_f64(sample * drive) / norm
            }
            OutputProtection::HardClip => {
                if sample > 1.0 {
                    self.telemetry.protection_clamp_count =
                        self.telemetry.protection_clamp_count.saturating_add(1);
                    1.0
                } else if sample < -1.0 {
                    self.telemetry.protection_clamp_count =
                        self.telemetry.protection_clamp_count.saturating_add(1);
                    -1.0
                } else {
                    sample
                }
            }
        }
    }

    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut sanitized = self.telemetry.sanitized_non_finite_count;
        let in_l = sanitize_f64(left, &mut sanitized);
        let in_r = sanitize_f64(right, &mut sanitized);
        self.telemetry.sanitized_non_finite_count = sanitized;

        let attack_db = self.attack_db_smoother.next();
        let sustain_db = self.sustain_db_smoother.next();
        let sensitivity = self.sensitivity_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_linear_smoother.next();
        let link = self.link_smoother.next();
        let active = self.bypass_smoother.next();

        let (work_l, work_r) = match self.config.topology {
            ChannelTopology::MidSide => {
                let mid = 0.5 * (in_l + in_r);
                let side = 0.5 * (in_l - in_r);
                (mid, side)
            }
            ChannelTopology::DualMono | ChannelTopology::StereoLinked => (in_l, in_r),
        };

        let det_l = self.hp_left.process(work_l);
        let det_r = self.hp_right.process(work_r);
        let (fl, sl) = self.env_left.process(det_l, self.config.detection_mode);
        let (fr, sr) = self.env_right.process(det_r, self.config.detection_mode);

        let (gain_l, gain_r) = match self.config.topology {
            ChannelTopology::StereoLinked => {
                let linked_fast = max_f64(fl, fr);
                let linked_slow = max_f64(sl, sr);
                let g_link = self.compute_gains(
                    linked_fast,
                    linked_slow,
                    attack_db,
                    sustain_db,
                    sensitivity,
                );
                let gl_ind = self.compute_gains(fl, sl, attack_db, sustain_db, sensitivity);
                let gr_ind = self.compute_gains(fr, sr, attack_db, sustain_db, sensitivity);
                (
                    gl_ind * (1.0 - link) + g_link * link,
                    gr_ind * (1.0 - link) + g_link * link,
                )
            }
            ChannelTopology::DualMono | ChannelTopology::MidSide => {
                let gl = self.compute_gains(fl, sl, attack_db, sustain_db, sensitivity);
                let gr = self.compute_gains(fr, sr, attack_db, sustain_db, sensitivity);
                (gl, gr)
            }
        };

        let shaped_l = work_l * gain_l;
        let shaped_r = work_r * gain_r;

        let (wet_l, wet_r) = match self.config.topology {
            ChannelTopology::MidSide => (shaped_l + shaped_r, shaped_l - shaped_r),
            ChannelTopology::DualMono | ChannelTopology::StereoLinked => (shaped_l, shaped_r),
        };

        let mixed_l = if self.delta_listen {
            (wet_l - in_l) * mix
        } else {
            in_l + (wet_l - in_l) * mix
        };
        let mixed_r = if self.delta_listen {
            (wet_r - in_r) * mix
        } else {
            in_r + (wet_r - in_r) * mix
        };

        let trimmed_l = mixed_l * trim;
        let trimmed_r = mixed_r * trim;
        let prot_l = self.apply_protection(trimmed_l);
        let prot_r = self.apply_protection(trimmed_r);

        let mut out_l = in_l + (prot_l - in_l) * active;
        let mut out_r = in_r + (prot_r - in_r) * active;

        let mut out_sanitized = self.telemetry.sanitized_non_finite_count;
        out_l = sanitize_f64(out_l, &mut out_sanitized);
        out_r = sanitize_f64(out_r, &mut out_sanitized);
        self.telemetry.sanitized_non_finite_count = out_sanitized;

        let peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        if peak > self.telemetry.output_peak_abs {
            self.telemetry.output_peak_abs = peak;
        }
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(f64::from(left), f64::from(right));
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_sample_f64(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }
}

pub fn shape_stereo_transient_slice(
    sample_rate: f64,
    config: TransientShaperConfig,
    left: &mut [f32],
    right: &mut [f32],
) -> Result<TransientShaperTelemetry, TransientShaperError> {
    let mut processor = TransientShaperProcessor::new(sample_rate, config)?;
    processor.process_block(left, right)?;
    Ok(processor.telemetry())
}

pub fn recommended_buffer_min_frames(sample_rate: f64) -> usize {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return 0;
    }
    let frames = sample_rate * 0.001 * 2.0;
    if frames < 1.0 {
        1
    } else {
        min_f64(frames, 4096.0) as usize
    }
}
