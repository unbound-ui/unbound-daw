#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_ATTACK_FAST_MS: f32 = 0.1;
const MAX_ATTACK_FAST_MS: f32 = 50.0;
const MIN_ATTACK_SLOW_MS: f32 = 5.0;
const MAX_ATTACK_SLOW_MS: f32 = 500.0;
const MIN_SUSTAIN_FAST_MS: f32 = 1.0;
const MAX_SUSTAIN_FAST_MS: f32 = 200.0;
const MIN_SUSTAIN_SLOW_MS: f32 = 20.0;
const MAX_SUSTAIN_SLOW_MS: f32 = 2000.0;
const MIN_SENSITIVITY: f32 = 0.1;
const MAX_SENSITIVITY: f32 = 4.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_SOFT_CLIP_DRIVE: f32 = 0.5;
const MAX_SOFT_CLIP_DRIVE: f32 = 4.0;
const EPS_LINEAR: f32 = 1.0e-7;
const FLOOR_DB: f32 = -120.0;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const SQRT_2: f64 = 1.414_213_562_373_095_1;
const INV_SQRT_2: f64 = 0.707_106_781_186_547_6;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[inline]
pub fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
pub fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
pub fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
pub fn min_f32(a: f32, b: f32) -> f32 {
    if a <= b { a } else { b }
}

#[inline]
pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[inline]
pub fn sqrt_f32(x: f32) -> f32 {
    sqrt_f64(x as f64) as f32
}

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mut k = exp_raw - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if exp_raw == 0 {
        let scaled = x * 4_503_599_627_370_496.0;
        let sbits = scaled.to_bits();
        let sexp = ((sbits >> 52) & 0x7ff) as i64;
        k = sexp - 1023 - 52;
        m = f64::from_bits((sbits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    }
    if m > SQRT_2 {
        m *= 0.5;
        k += 1;
    } else if m < INV_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1;
    while n < 12 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = (x / LN_2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i64;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let pow2 = if k >= -1022 && k <= 1023 {
        f64::from_bits(((k + 1023) as u64) << 52)
    } else if k < -1022 {
        let shift = -1022 - k;
        if shift > 52 {
            0.0
        } else {
            f64::from_bits(1_u64 << (52 - shift))
        }
    } else {
        f64::INFINITY
    };
    sum * pow2
}

#[inline]
pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

#[inline]
pub fn db_to_linear_f32(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        return 0.0;
    }
    pow10_f64((db as f64) * 0.05) as f32
}

#[inline]
pub fn linear_to_db_f32(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= EPS_LINEAR {
        return FLOOR_DB;
    }
    max_f32(FLOOR_DB, (20.0 * log10_f64(lin as f64)) as f32)
}

#[inline]
pub fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e = exp_f64((2.0 * x) as f64);
    ((e - 1.0) / (e + 1.0)) as f32
}

#[inline]
pub fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau = max_f32(time_ms, 0.01) * 0.001;
    let sr = max_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    let c = exp_f64(-1.0 / ((tau as f64) * (sr as f64)));
    clamp_f64(c, 0.0, 0.999_999_5) as f32
}

#[inline]
fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        *hash ^= bytes[i] as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
}

#[inline]
fn fnv1a_update_f32(hash: &mut u64, value: f32) {
    let norm = if value == 0.0 { 0.0_f32 } else { value };
    let bytes = norm.to_bits().to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        *hash ^= bytes[i] as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGainDb,
    InvalidSustainGainDb,
    InvalidAttackEnvTimeMs,
    InvalidSustainEnvTimeMs,
    InvalidSensitivity,
    InvalidThresholdDb,
    InvalidStereoLink,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidSoftClipDrive,
    InvalidBlockLength,
    InvalidNonFiniteInput,
    InvalidChannelCount,
}

impl TransientShaperError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidAttackGainDb => "起音增益无效，必须在 -24 dB 至 +24 dB 之间。",
            Self::InvalidSustainGainDb => "延音增益无效，必须在 -24 dB 至 +24 dB 之间。",
            Self::InvalidAttackEnvTimeMs => {
                "起音包络时间常数无效，快包络需在 0.1~50 ms、慢包络需在 5~500 ms 且慢包络大于快包络。"
            }
            Self::InvalidSustainEnvTimeMs => {
                "延音包络时间常数无效，快包络需在 1~200 ms、慢包络需在 20~2000 ms 且慢包络大于快包络。"
            }
            Self::InvalidSensitivity => "瞬态检测灵敏度无效，必须在 0.1 至 4.0 之间。",
            Self::InvalidThresholdDb => "门限电平无效，必须在 -60 dB 至 0 dB 之间。",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputTrimDb => "输出微调增益无效，必须在 -24 dB 至 +24 dB 之间。",
            Self::InvalidSoftClipDrive => "软削波驱动系数无效，必须在 0.5 至 4.0 之间。",
            Self::InvalidBlockLength => "立体声左右声道缓冲区长度不一致或交错缓冲区不是偶数长度。",
            Self::InvalidNonFiniteInput => "输入采样包含非有限数值（NaN 或无穷大）。",
            Self::InvalidChannelCount => "声道数量不受支持，仅支持单声道或立体声。",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    RmsApprox,
    SidechainExternal,
}

impl DetectionMode {
    fn code(self) -> u64 {
        match self {
            Self::Peak => 1,
            Self::RmsApprox => 2,
            Self::SidechainExternal => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    Independent,
    LinkedMax,
    LinkedAverage,
    MidSide,
}

impl ChannelLinkMode {
    fn code(self) -> u64 {
        match self {
            Self::Independent => 1,
            Self::LinkedMax => 2,
            Self::LinkedAverage => 3,
            Self::MidSide => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeTopology {
    DualDifferential,
    RatioNormalized,
    LogDomainDifferential,
}

impl EnvelopeTopology {
    fn code(self) -> u64 {
        match self {
            Self::DualDifferential => 1,
            Self::RatioNormalized => 2,
            Self::LogDomainDifferential => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputProtection {
    Bypass,
    SoftTanh,
    HardClamp,
}

impl OutputProtection {
    fn code(self) -> u64 {
        match self {
            Self::Bypass => 1,
            Self::SoftTanh => 2,
            Self::HardClamp => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientPreset {
    Neutral,
    SnarePunch,
    KickTighten,
    RoomTame,
    AcousticPluck,
    BusGlueTransient,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub attack_fast_ms: f32,
    pub attack_slow_ms: f32,
    pub sustain_fast_ms: f32,
    pub sustain_slow_ms: f32,
    pub attack_sensitivity: f32,
    pub sustain_sensitivity: f32,
    pub threshold_db: f32,
    pub stereo_link: f32,
    pub wet_mix: f32,
    pub output_trim_db: f32,
    pub soft_clip_drive: f32,
    pub detection_mode: DetectionMode,
    pub channel_link_mode: ChannelLinkMode,
    pub topology: EnvelopeTopology,
    pub output_protection: OutputProtection,
}

impl TransientShaperConfig {
    pub fn neutral(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            attack_fast_ms: 1.5,
            attack_slow_ms: 35.0,
            sustain_fast_ms: 25.0,
            sustain_slow_ms: 260.0,
            attack_sensitivity: 1.0,
            sustain_sensitivity: 1.0,
            threshold_db: -48.0,
            stereo_link: 1.0,
            wet_mix: 1.0,
            output_trim_db: 0.0,
            soft_clip_drive: 1.0,
            detection_mode: DetectionMode::Peak,
            channel_link_mode: ChannelLinkMode::LinkedMax,
            topology: EnvelopeTopology::RatioNormalized,
            output_protection: OutputProtection::SoftTanh,
        }
    }

    pub fn from_preset(
        preset: TransientPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, TransientShaperError> {
        let mut cfg = Self::neutral(sample_rate_hz);
        match preset {
            TransientPreset::Neutral => {}
            TransientPreset::SnarePunch => {
                cfg.attack_gain_db = 7.5;
                cfg.sustain_gain_db = -3.0;
                cfg.attack_fast_ms = 0.8;
                cfg.attack_slow_ms = 28.0;
                cfg.sustain_fast_ms = 18.0;
                cfg.sustain_slow_ms = 180.0;
                cfg.attack_sensitivity = 1.4;
                cfg.sustain_sensitivity = 1.1;
                cfg.threshold_db = -42.0;
            }
            TransientPreset::KickTighten => {
                cfg.attack_gain_db = 5.5;
                cfg.sustain_gain_db = -6.0;
                cfg.attack_fast_ms = 1.2;
                cfg.attack_slow_ms = 40.0;
                cfg.sustain_fast_ms = 30.0;
                cfg.sustain_slow_ms = 240.0;
                cfg.attack_sensitivity = 1.3;
                cfg.sustain_sensitivity = 1.25;
                cfg.threshold_db = -40.0;
            }
            TransientPreset::RoomTame => {
                cfg.attack_gain_db = 1.5;
                cfg.sustain_gain_db = -10.0;
                cfg.attack_fast_ms = 2.0;
                cfg.attack_slow_ms = 55.0;
                cfg.sustain_fast_ms = 35.0;
                cfg.sustain_slow_ms = 420.0;
                cfg.attack_sensitivity = 1.0;
                cfg.sustain_sensitivity = 1.5;
                cfg.threshold_db = -50.0;
                cfg.detection_mode = DetectionMode::RmsApprox;
            }
            TransientPreset::AcousticPluck => {
                cfg.attack_gain_db = 4.5;
                cfg.sustain_gain_db = 3.5;
                cfg.attack_fast_ms = 1.0;
                cfg.attack_slow_ms = 32.0;
                cfg.sustain_fast_ms = 28.0;
                cfg.sustain_slow_ms = 320.0;
                cfg.attack_sensitivity = 1.2;
                cfg.sustain_sensitivity = 1.1;
                cfg.threshold_db = -52.0;
                cfg.channel_link_mode = ChannelLinkMode::LinkedAverage;
            }
            TransientPreset::BusGlueTransient => {
                cfg.attack_gain_db = -2.5;
                cfg.sustain_gain_db = 2.0;
                cfg.attack_fast_ms = 2.5;
                cfg.attack_slow_ms = 60.0;
                cfg.sustain_fast_ms = 40.0;
                cfg.sustain_slow_ms = 380.0;
                cfg.attack_sensitivity = 0.9;
                cfg.sustain_sensitivity = 0.9;
                cfg.threshold_db = -36.0;
                cfg.wet_mix = 0.65;
                cfg.topology = EnvelopeTopology::LogDomainDifferential;
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !self.attack_gain_db.is_finite()
            || self.attack_gain_db < MIN_GAIN_DB
            || self.attack_gain_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidAttackGainDb);
        }
        if !self.sustain_gain_db.is_finite()
            || self.sustain_gain_db < MIN_GAIN_DB
            || self.sustain_gain_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidSustainGainDb);
        }
        if !self.attack_fast_ms.is_finite()
            || !self.attack_slow_ms.is_finite()
            || self.attack_fast_ms < MIN_ATTACK_FAST_MS
            || self.attack_fast_ms > MAX_ATTACK_FAST_MS
            || self.attack_slow_ms < MIN_ATTACK_SLOW_MS
            || self.attack_slow_ms > MAX_ATTACK_SLOW_MS
            || self.attack_slow_ms <= self.attack_fast_ms
        {
            return Err(TransientShaperError::InvalidAttackEnvTimeMs);
        }
        if !self.sustain_fast_ms.is_finite()
            || !self.sustain_slow_ms.is_finite()
            || self.sustain_fast_ms < MIN_SUSTAIN_FAST_MS
            || self.sustain_fast_ms > MAX_SUSTAIN_FAST_MS
            || self.sustain_slow_ms < MIN_SUSTAIN_SLOW_MS
            || self.sustain_slow_ms > MAX_SUSTAIN_SLOW_MS
            || self.sustain_slow_ms <= self.sustain_fast_ms
        {
            return Err(TransientShaperError::InvalidSustainEnvTimeMs);
        }
        if !self.attack_sensitivity.is_finite()
            || !self.sustain_sensitivity.is_finite()
            || self.attack_sensitivity < MIN_SENSITIVITY
            || self.attack_sensitivity > MAX_SENSITIVITY
            || self.sustain_sensitivity < MIN_SENSITIVITY
            || self.sustain_sensitivity > MAX_SENSITIVITY
        {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(TransientShaperError::InvalidThresholdDb);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TransientShaperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
        {
            return Err(TransientShaperError::InvalidOutputTrimDb);
        }
        if !self.soft_clip_drive.is_finite()
            || self.soft_clip_drive < MIN_SOFT_CLIP_DRIVE
            || self.soft_clip_drive > MAX_SOFT_CLIP_DRIVE
        {
            return Err(TransientShaperError::InvalidSoftClipDrive);
        }
        Ok(())
    }

    pub fn fingerprint_u64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        fnv1a_update_f32(&mut h, self.sample_rate_hz);
        fnv1a_update_f32(&mut h, self.attack_gain_db);
        fnv1a_update_f32(&mut h, self.sustain_gain_db);
        fnv1a_update_f32(&mut h, self.attack_fast_ms);
        fnv1a_update_f32(&mut h, self.attack_slow_ms);
        fnv1a_update_f32(&mut h, self.sustain_fast_ms);
        fnv1a_update_f32(&mut h, self.sustain_slow_ms);
        fnv1a_update_f32(&mut h, self.attack_sensitivity);
        fnv1a_update_f32(&mut h, self.sustain_sensitivity);
        fnv1a_update_f32(&mut h, self.threshold_db);
        fnv1a_update_f32(&mut h, self.stereo_link);
        fnv1a_update_f32(&mut h, self.wet_mix);
        fnv1a_update_f32(&mut h, self.output_trim_db);
        fnv1a_update_f32(&mut h, self.soft_clip_drive);
        fnv1a_update_u64(&mut h, self.detection_mode.code());
        fnv1a_update_u64(&mut h, self.channel_link_mode.code());
        fnv1a_update_u64(&mut h, self.topology.code());
        fnv1a_update_u64(&mut h, self.output_protection.code());
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EnvelopePairState {
    fast_env: f32,
    slow_env: f32,
    rms_sq: f32,
    fast_coeff_att: f32,
    fast_coeff_rel: f32,
    slow_coeff_att: f32,
    slow_coeff_rel: f32,
    rms_coeff: f32,
}

impl EnvelopePairState {
    fn new(fast_ms: f32, slow_ms: f32, sample_rate_hz: f32) -> Self {
        let mut s = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            rms_sq: 0.0,
            fast_coeff_att: 0.0,
            fast_coeff_rel: 0.0,
            slow_coeff_att: 0.0,
            slow_coeff_rel: 0.0,
            rms_coeff: 0.0,
        };
        s.update_coeffs(fast_ms, slow_ms, sample_rate_hz);
        s
    }

    fn update_coeffs(&mut self, fast_ms: f32, slow_ms: f32, sample_rate_hz: f32) {
        self.fast_coeff_att = one_pole_coeff(fast_ms, sample_rate_hz);
        self.fast_coeff_rel = one_pole_coeff(fast_ms * 2.0, sample_rate_hz);
        self.slow_coeff_att = one_pole_coeff(slow_ms, sample_rate_hz);
        self.slow_coeff_rel = one_pole_coeff(slow_ms * 2.5, sample_rate_hz);
        self.rms_coeff = one_pole_coeff(max_f32(fast_ms * 2.0, 2.0), sample_rate_hz);
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.rms_sq = 0.0;
    }

    fn tick(&mut self, sample_abs: f32, mode: DetectionMode) -> (f32, f32) {
        let level = match mode {
            DetectionMode::RmsApprox => {
                let sq = sample_abs * sample_abs;
                self.rms_sq = self.rms_coeff * self.rms_sq + (1.0 - self.rms_coeff) * sq;
                sqrt_f32(max_f32(self.rms_sq, 0.0))
            }
            DetectionMode::Peak | DetectionMode::SidechainExternal => sample_abs,
        };

        let fc = if level > self.fast_env {
            self.fast_coeff_att
        } else {
            self.fast_coeff_rel
        };
        self.fast_env = fc * self.fast_env + (1.0 - fc) * level;

        let sc = if level > self.slow_env {
            self.slow_coeff_att
        } else {
            self.slow_coeff_rel
        };
        self.slow_env = sc * self.slow_env + (1.0 - sc) * level;

        (self.fast_env, self.slow_env)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    attack_pair: EnvelopePairState,
    sustain_pair: EnvelopePairState,
    smoothed_attack_db: f32,
    smoothed_sustain_db: f32,
    last_attack_diff: f32,
    last_sustain_diff: f32,
    last_gain_linear: f32,
}

impl ChannelState {
    fn new(config: &TransientShaperConfig) -> Self {
        Self {
            attack_pair: EnvelopePairState::new(
                config.attack_fast_ms,
                config.attack_slow_ms,
                config.sample_rate_hz,
            ),
            sustain_pair: EnvelopePairState::new(
                config.sustain_fast_ms,
                config.sustain_slow_ms,
                config.sample_rate_hz,
            ),
            smoothed_attack_db: 0.0,
            smoothed_sustain_db: 0.0,
            last_attack_diff: 0.0,
            last_sustain_diff: 0.0,
            last_gain_linear: 1.0,
        }
    }

    fn update_coeffs(&mut self, config: &TransientShaperConfig) {
        self.attack_pair.update_coeffs(
            config.attack_fast_ms,
            config.attack_slow_ms,
            config.sample_rate_hz,
        );
        self.sustain_pair.update_coeffs(
            config.sustain_fast_ms,
            config.sustain_slow_ms,
            config.sample_rate_hz,
        );
    }

    fn reset(&mut self) {
        self.attack_pair.reset();
        self.sustain_pair.reset();
        self.smoothed_attack_db = 0.0;
        self.smoothed_sustain_db = 0.0;
        self.last_attack_diff = 0.0;
        self.last_sustain_diff = 0.0;
        self.last_gain_linear = 1.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTelemetry {
    pub attack_env_diff: f32,
    pub sustain_env_diff: f32,
    pub applied_attack_db: f32,
    pub applied_sustain_db: f32,
    pub total_gain_linear: f32,
    pub clipped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrameOutput {
    pub left: f32,
    pub right: f32,
    pub telemetry: FrameTelemetry,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockMetrics {
    pub frames_processed: u64,
    pub input_peak: f32,
    pub output_peak: f32,
    pub max_attack_boost_db: f32,
    pub max_attack_cut_db: f32,
    pub max_sustain_boost_db: f32,
    pub max_sustain_cut_db: f32,
    pub non_finite_sanitized: u64,
    pub clipped_count: u64,
}

impl BlockMetrics {
    pub fn empty() -> Self {
        Self {
            frames_processed: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            max_attack_boost_db: 0.0,
            max_attack_cut_db: 0.0,
            max_sustain_boost_db: 0.0,
            max_sustain_cut_db: 0.0,
            non_finite_sanitized: 0,
            clipped_count: 0,
        }
    }

    fn record_frame(&mut self, in_peak: f32, out_peak: f32, telemetry: &FrameTelemetry) {
        self.frames_processed = self.frames_processed.saturating_add(1);
        self.input_peak = max_f32(self.input_peak, in_peak);
        self.output_peak = max_f32(self.output_peak, out_peak);
        if telemetry.applied_attack_db > self.max_attack_boost_db {
            self.max_attack_boost_db = telemetry.applied_attack_db;
        }
        if telemetry.applied_attack_db < self.max_attack_cut_db {
            self.max_attack_cut_db = telemetry.applied_attack_db;
        }
        if telemetry.applied_sustain_db > self.max_sustain_boost_db {
            self.max_sustain_boost_db = telemetry.applied_sustain_db;
        }
        if telemetry.applied_sustain_db < self.max_sustain_cut_db {
            self.max_sustain_cut_db = telemetry.applied_sustain_db;
        }
        if telemetry.clipped {
            self.clipped_count = self.clipped_count.saturating_add(1);
        }
    }
}

fn compute_env_difference(
    fast: f32,
    slow: f32,
    threshold_lin: f32,
    sensitivity: f32,
    topology: EnvelopeTopology,
) -> f32 {
    let ref_level = max_f32(fast, slow);
    if ref_level <= threshold_lin {
        return 0.0;
    }
    let raw = fast - slow;
    let shaped = match topology {
        EnvelopeTopology::DualDifferential => raw * sensitivity,
        EnvelopeTopology::RatioNormalized => {
            (raw / max_f32(ref_level, threshold_lin)) * sensitivity
        }
        EnvelopeTopology::LogDomainDifferential => {
            let f_db = linear_to_db_f32(max_f32(fast, threshold_lin));
            let s_db = linear_to_db_f32(max_f32(slow, threshold_lin));
            ((f_db - s_db) / 24.0) * sensitivity
        }
    };
    clamp_f32(shaped, -1.0, 1.0)
}

fn apply_output_protection(sample: f32, mode: OutputProtection, drive: f32) -> (f32, bool) {
    match mode {
        OutputProtection::Bypass => (sample, abs_f32(sample) > 1.0),
        OutputProtection::HardClamp => {
            let clipped = sample > 1.0 || sample < -1.0;
            (clamp_f32(sample, -1.0, 1.0), clipped)
        }
        OutputProtection::SoftTanh => {
            if abs_f32(sample) <= 0.85 {
                return (sample, false);
            }
            let d = max_f32(drive, 0.5);
            let norm = tanh_f32(d);
            let out = if abs_f32(norm) > EPS_LINEAR {
                tanh_f32(sample * d) / norm
            } else {
                sample
            };
            (clamp_f32(out, -1.0, 1.0), abs_f32(sample) > 1.0)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualEnvelopeTransientShaper {
    config: TransientShaperConfig,
    left: ChannelState,
    right: ChannelState,
    threshold_lin: f32,
    trim_lin: f32,
    gain_smooth_coeff: f32,
    bypassed: bool,
    metrics: BlockMetrics,
}

impl DualEnvelopeTransientShaper {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let threshold_lin = db_to_linear_f32(config.threshold_db);
        let trim_lin = db_to_linear_f32(config.output_trim_db);
        let gain_smooth_coeff = one_pole_coeff(0.5, config.sample_rate_hz);
        Ok(Self {
            left: ChannelState::new(&config),
            right: ChannelState::new(&config),
            config,
            threshold_lin,
            trim_lin,
            gain_smooth_coeff,
            bypassed: false,
            metrics: BlockMetrics::empty(),
        })
    }

    pub fn from_preset(
        preset: TransientPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, TransientShaperError> {
        let cfg = TransientShaperConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn set_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.config = config;
        self.left.update_coeffs(&self.config);
        self.right.update_coeffs(&self.config);
        self.threshold_lin = db_to_linear_f32(self.config.threshold_db);
        self.trim_lin = db_to_linear_f32(self.config.output_trim_db);
        self.gain_smooth_coeff = one_pole_coeff(0.5, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.metrics = BlockMetrics::empty();
    }

    pub fn reset_metrics(&mut self) {
        self.metrics = BlockMetrics::empty();
    }

    pub fn config(&self) -> &TransientShaperConfig {
        &self.config
    }

    pub fn metrics(&self) -> &BlockMetrics {
        &self.metrics
    }

    pub fn current_gain_linear_left(&self) -> f32 {
        self.left.last_gain_linear
    }

    pub fn current_gain_linear_right(&self) -> f32 {
        self.right.last_gain_linear
    }

    fn sanitize(&mut self, x: f32) -> f32 {
        if x.is_finite() {
            x
        } else {
            self.metrics.non_finite_sanitized = self.metrics.non_finite_sanitized.saturating_add(1);
            0.0
        }
    }

    fn compute_channel_gain(
        channel: &mut ChannelState,
        det_abs: f32,
        config: &TransientShaperConfig,
        threshold_lin: f32,
        gain_smooth_coeff: f32,
    ) -> (f32, f32, f32, f32, f32) {
        let (att_fast, att_slow) = channel.attack_pair.tick(det_abs, config.detection_mode);
        let (sus_fast, sus_slow) = channel.sustain_pair.tick(det_abs, config.detection_mode);

        let att_diff = compute_env_difference(
            att_fast,
            att_slow,
            threshold_lin,
            config.attack_sensitivity,
            config.topology,
        );
        let sus_diff = compute_env_difference(
            sus_fast,
            sus_slow,
            threshold_lin,
            config.sustain_sensitivity,
            config.topology,
        );

        let att_amount = max_f32(0.0, att_diff);
        let sus_amount = max_f32(0.0, -sus_diff);

        let target_att_db = att_amount * config.attack_gain_db;
        let target_sus_db = sus_amount * config.sustain_gain_db;

        channel.smoothed_attack_db = gain_smooth_coeff * channel.smoothed_attack_db
            + (1.0 - gain_smooth_coeff) * target_att_db;
        channel.smoothed_sustain_db = gain_smooth_coeff * channel.smoothed_sustain_db
            + (1.0 - gain_smooth_coeff) * target_sus_db;

        channel.last_attack_diff = att_diff;
        channel.last_sustain_diff = sus_diff;

        let total_db = clamp_f32(
            channel.smoothed_attack_db + channel.smoothed_sustain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
        );
        let gain_lin = db_to_linear_f32(total_db);
        channel.last_gain_linear = gain_lin;
        (
            gain_lin,
            att_diff,
            sus_diff,
            channel.smoothed_attack_db,
            channel.smoothed_sustain_db,
        )
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = self.sanitize(input);
        if self.bypassed {
            let t = FrameTelemetry {
                attack_env_diff: 0.0,
                sustain_env_diff: 0.0,
                applied_attack_db: 0.0,
                applied_sustain_db: 0.0,
                total_gain_linear: 1.0,
                clipped: false,
            };
            self.metrics.record_frame(abs_f32(dry), abs_f32(dry), &t);
            return dry;
        }
        let (gain_lin, att_diff, sus_diff, app_att, app_sus) = Self::compute_channel_gain(
            &mut self.left,
            abs_f32(dry),
            &self.config,
            self.threshold_lin,
            self.gain_smooth_coeff,
        );
        let wet_raw = dry * gain_lin * self.trim_lin;
        let mixed = dry * (1.0 - self.config.wet_mix) + wet_raw * self.config.wet_mix;
        let (out, clipped) = apply_output_protection(
            mixed,
            self.config.output_protection,
            self.config.soft_clip_drive,
        );
        let telemetry = FrameTelemetry {
            attack_env_diff: att_diff,
            sustain_env_diff: sus_diff,
            applied_attack_db: app_att,
            applied_sustain_db: app_sus,
            total_gain_linear: gain_lin,
            clipped,
        };
        self.metrics
            .record_frame(abs_f32(dry), abs_f32(out), &telemetry);
        out
    }

    pub fn process_frame_stereo(&mut self, left_in: f32, right_in: f32) -> StereoFrameOutput {
        self.process_frame_sidechain(left_in, right_in, left_in, right_in)
    }

    pub fn process_frame_sidechain(
        &mut self,
        left_in: f32,
        right_in: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> StereoFrameOutput {
        let dry_l = self.sanitize(left_in);
        let dry_r = self.sanitize(right_in);
        if self.bypassed {
            let t = FrameTelemetry {
                attack_env_diff: 0.0,
                sustain_env_diff: 0.0,
                applied_attack_db: 0.0,
                applied_sustain_db: 0.0,
                total_gain_linear: 1.0,
                clipped: false,
            };
            self.metrics.record_frame(
                max_f32(abs_f32(dry_l), abs_f32(dry_r)),
                max_f32(abs_f32(dry_l), abs_f32(dry_r)),
                &t,
            );
            return StereoFrameOutput {
                left: dry_l,
                right: dry_r,
                telemetry: t,
            };
        }

        let sc_l = abs_f32(self.sanitize(sc_left));
        let sc_r = abs_f32(self.sanitize(sc_right));

        let (det_l, det_r) = match self.config.channel_link_mode {
            ChannelLinkMode::Independent => (sc_l, sc_r),
            ChannelLinkMode::LinkedMax => {
                let mx = max_f32(sc_l, sc_r);
                let link = self.config.stereo_link;
                (
                    sc_l * (1.0 - link) + mx * link,
                    sc_r * (1.0 - link) + mx * link,
                )
            }
            ChannelLinkMode::LinkedAverage => {
                let avg = 0.5 * (sc_l + sc_r);
                let link = self.config.stereo_link;
                (
                    sc_l * (1.0 - link) + avg * link,
                    sc_r * (1.0 - link) + avg * link,
                )
            }
            ChannelLinkMode::MidSide => {
                let mid = 0.5 * (sc_l + sc_r);
                let side = 0.5 * abs_f32(sc_l - sc_r);
                let link = self.config.stereo_link;
                (
                    mid * (1.0 - link) + max_f32(mid, side) * link,
                    side * (1.0 - link) + max_f32(mid, side) * link,
                )
            }
        };

        let (gain_l, att_dl, sus_dl, app_al, app_sl) = Self::compute_channel_gain(
            &mut self.left,
            det_l,
            &self.config,
            self.threshold_lin,
            self.gain_smooth_coeff,
        );
        let (gain_r, att_dr, sus_dr, app_ar, app_sr) = Self::compute_channel_gain(
            &mut self.right,
            det_r,
            &self.config,
            self.threshold_lin,
            self.gain_smooth_coeff,
        );

        let (wet_l, wet_r) = if self.config.channel_link_mode == ChannelLinkMode::MidSide {
            let mid_in = 0.5 * (dry_l + dry_r);
            let side_in = 0.5 * (dry_l - dry_r);
            let mid_out = mid_in * gain_l * self.trim_lin;
            let side_out = side_in * gain_r * self.trim_lin;
            (mid_out + side_out, mid_out - side_out)
        } else {
            (
                dry_l * gain_l * self.trim_lin,
                dry_r * gain_r * self.trim_lin,
            )
        };

        let mix = self.config.wet_mix;
        let mixed_l = dry_l * (1.0 - mix) + wet_l * mix;
        let mixed_r = dry_r * (1.0 - mix) + wet_r * mix;

        let (out_l, clip_l) = apply_output_protection(
            mixed_l,
            self.config.output_protection,
            self.config.soft_clip_drive,
        );
        let (out_r, clip_r) = apply_output_protection(
            mixed_r,
            self.config.output_protection,
            self.config.soft_clip_drive,
        );

        let telemetry = FrameTelemetry {
            attack_env_diff: 0.5 * (att_dl + att_dr),
            sustain_env_diff: 0.5 * (sus_dl + sus_dr),
            applied_attack_db: 0.5 * (app_al + app_ar),
            applied_sustain_db: 0.5 * (app_sl + app_sr),
            total_gain_linear: 0.5 * (gain_l + gain_r),
            clipped: clip_l || clip_r,
        };
        let in_pk = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        let out_pk = max_f32(abs_f32(out_l), abs_f32(out_r));
        self.metrics.record_frame(in_pk, out_pk, &telemetry);

        StereoFrameOutput {
            left: out_l,
            right: out_r,
            telemetry,
        }
    }

    pub fn process_block_mono(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<BlockMetrics, TransientShaperError> {
        let mut block = BlockMetrics::empty();
        let prev_non_finite = self.metrics.non_finite_sanitized;
        let prev_clipped = self.metrics.clipped_count;
        let prev_frames = self.metrics.frames_processed;
        let mut i = 0;
        while i < buffer.len() {
            let in_pk = abs_f32(if buffer[i].is_finite() {
                buffer[i]
            } else {
                0.0
            });
            let out = self.process_sample_mono(buffer[i]);
            buffer[i] = out;
            let t = FrameTelemetry {
                attack_env_diff: self.left.last_attack_diff,
                sustain_env_diff: self.left.last_sustain_diff,
                applied_attack_db: self.left.smoothed_attack_db,
                applied_sustain_db: self.left.smoothed_sustain_db,
                total_gain_linear: self.left.last_gain_linear,
                clipped: false,
            };
            block.record_frame(in_pk, abs_f32(out), &t);
            i += 1;
        }
        block.frames_processed = self.metrics.frames_processed.saturating_sub(prev_frames);
        block.non_finite_sanitized = self
            .metrics
            .non_finite_sanitized
            .saturating_sub(prev_non_finite);
        block.clipped_count = self.metrics.clipped_count.saturating_sub(prev_clipped);
        Ok(block)
    }

    pub fn process_block_stereo_deinterleaved(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<BlockMetrics, TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::InvalidBlockLength);
        }
        let mut block = BlockMetrics::empty();
        let prev_non_finite = self.metrics.non_finite_sanitized;
        let mut i = 0;
        while i < left.len() {
            let in_l = if left[i].is_finite() { left[i] } else { 0.0 };
            let in_r = if right[i].is_finite() { right[i] } else { 0.0 };
            let res = self.process_frame_stereo(left[i], right[i]);
            left[i] = res.left;
            right[i] = res.right;
            block.record_frame(
                max_f32(abs_f32(in_l), abs_f32(in_r)),
                max_f32(abs_f32(res.left), abs_f32(res.right)),
                &res.telemetry,
            );
            i += 1;
        }
        block.non_finite_sanitized = self
            .metrics
            .non_finite_sanitized
            .saturating_sub(prev_non_finite);
        Ok(block)
    }

    pub fn process_block_stereo_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<BlockMetrics, TransientShaperError> {
        if buffer.len() % 2 != 0 {
            return Err(TransientShaperError::InvalidBlockLength);
        }
        let mut block = BlockMetrics::empty();
        let prev_non_finite = self.metrics.non_finite_sanitized;
        let mut i = 0;
        while i < buffer.len() {
            let in_l = if buffer[i].is_finite() {
                buffer[i]
            } else {
                0.0
            };
            let in_r = if buffer[i + 1].is_finite() {
                buffer[i + 1]
            } else {
                0.0
            };
            let res = self.process_frame_stereo(buffer[i], buffer[i + 1]);
            buffer[i] = res.left;
            buffer[i + 1] = res.right;
            block.record_frame(
                max_f32(abs_f32(in_l), abs_f32(in_r)),
                max_f32(abs_f32(res.left), abs_f32(res.right)),
                &res.telemetry,
            );
            i += 2;
        }
        block.non_finite_sanitized = self
            .metrics
            .non_finite_sanitized
            .saturating_sub(prev_non_finite);
        Ok(block)
    }
}

#[cfg(test)]
mod tests;
