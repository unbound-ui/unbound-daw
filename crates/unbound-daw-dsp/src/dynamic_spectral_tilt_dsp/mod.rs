use core::fmt;

const PI_F32: f32 = core::f32::consts::PI;
const TAU_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const LOG10_E_F32: f32 = core::f32::consts::LOG10_E;
const LN10_F32: f32 = core::f32::consts::LN_10;
const INV_SQRT2_F32: f32 = core::f32::consts::FRAC_1_SQRT_2;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const EPS_ENERGY: f32 = 1.0e-12;
const MIN_DB: f32 = -120.0;
const MAX_BLOCK_SAMPLES: usize = 65_536;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_TILT_RANGE_DB: f32 = -24.0;
const MAX_TILT_RANGE_DB: f32 = 24.0;
const MIN_BASE_TILT_DB: f32 = -18.0;
const MAX_BASE_TILT_DB: f32 = 18.0;
const MIN_THRESHOLD_DB: f32 = -96.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_SLOPE_RATIO: f32 = 0.0;
const MAX_SLOPE_RATIO: f32 = 4.0;
const MIN_TIME_MS: f32 = 0.1;
const MAX_TIME_MS: f32 = 5_000.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_nan() {
        lo
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let t = truncated as f32;
    if t > x { t - 1.0 } else { t }
}

#[inline]
fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = 0x1fc0_0000_u32 + (x.to_bits() >> 1);
    let mut y = f32::from_bits(half_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
fn exp2_int(k: i32) -> f32 {
    if k <= -126 {
        return 0.0;
    }
    if k >= 127 {
        return f32::MAX;
    }
    let biased = ((k + 127) as u32) << 23;
    f32::from_bits(biased)
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f32::MAX } else { 0.0 };
    }
    let xc = clamp_f32(x, -80.0, 80.0);
    let kf = floor_f32(xc / LN2_F32 + 0.5);
    let k = kf as i32;
    let r = xc - kf * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + 0.5 * r2 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    poly * exp2_int(k)
}

#[inline]
fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return MIN_DB * LN10_F32 / 20.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 23) & 0xff) as i32;
    let mut e = exp_raw - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > core::f32::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    let poly =
        2.0 * (t + t3 * (1.0 / 3.0) + t5 * (1.0 / 5.0) + t7 * (1.0 / 7.0) + t9 * (1.0 / 9.0));
    (e as f32) * LN2_F32 + poly
}

#[inline]
fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * LOG10_E_F32
}

#[inline]
fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN10_F32)
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    pow10_f32(clamp_f32(db, MIN_DB, 48.0) * 0.05)
}

#[inline]
fn linear_to_db(amp: f32) -> f32 {
    let safe = max_f32(abs_f32(amp), 1.0e-6);
    clamp_f32(20.0 * log10_f32(safe), MIN_DB, 48.0)
}

#[inline]
fn energy_to_db(energy: f32) -> f32 {
    let safe = max_f32(energy, EPS_ENERGY);
    clamp_f32(10.0 * log10_f32(safe), MIN_DB, 48.0)
}

#[inline]
fn sin_cos_f32(angle: f32) -> (f32, f32) {
    let mut x = angle;
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = floor_f32(x / TAU_F32 + 0.5);
    x -= turns * TAU_F32;
    let mut sign_cos = 1.0;
    if x > core::f32::consts::FRAC_PI_2 {
        x = PI_F32 - x;
        sign_cos = -1.0;
    } else if x < -core::f32::consts::FRAC_PI_2 {
        x = -PI_F32 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0))));
    let cos_raw = 1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0)));
    (sin_val, sign_cos * cos_raw)
}

#[inline]
fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_s = max_f32(time_ms, MIN_TIME_MS) * 0.001;
    let denom = max_f32(tau_s * sample_rate_hz, 1.0e-4);
    clamp_f32(exp_f32(-1.0 / denom), 0.0, 0.999_999)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicTiltError {
    InvalidSampleRate,
    InvalidPivotFreq,
    InvalidTiltRange,
    InvalidBaseTiltDb,
    InvalidTargetTiltDb,
    InvalidThresholdDb,
    InvalidSlopeRatio,
    InvalidTimeConstant,
    InvalidMixRatio,
    InvalidOutputTrimDb,
    InvalidStereoLink,
    InvalidChannelLayout,
    BlockTooLarge,
}

impl DynamicTiltError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidPivotFreq => "倾斜中心频率无效，必须为有限正数且低于奈奎斯特安全边界",
            Self::InvalidTiltRange => "动态倾斜范围无效，必须为 0 至 24 分贝之间的有限值",
            Self::InvalidBaseTiltDb => "基础频谱倾斜无效，必须为 -18 至 18 分贝之间的有限值",
            Self::InvalidTargetTiltDb => "目标频谱倾斜无效，必须为 -18 至 18 分贝之间的有限值",
            Self::InvalidThresholdDb => "响度检测阈值无效，必须为 -96 至 0 分贝之间的有限值",
            Self::InvalidSlopeRatio => "动态斜率系数无效，必须为 0 至 4 之间的有限值",
            Self::InvalidTimeConstant => "包络时间常数无效，必须为 0.1 至 5000 毫秒之间的有限值",
            Self::InvalidMixRatio => "干湿比无效，必须为 0 至 1 之间的有限值",
            Self::InvalidOutputTrimDb => "输出增益微调无效，必须为 -24 至 24 分贝之间的有限值",
            Self::InvalidStereoLink => "立体声联动系数无效，必须为 0 至 1 之间的有限值",
            Self::InvalidChannelLayout => "左右声道缓冲长度不一致",
            Self::BlockTooLarge => "音频处理块长度超过实时安全上限",
        }
    }
}

impl fmt::Display for DynamicTiltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TiltMode {
    StaticOnly,
    LoudnessDriven,
    SpectralBalance,
    #[default]
    Hybrid,
}

impl TiltMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StaticOnly => "静态倾斜",
            Self::LoudnessDriven => "响度驱动",
            Self::SpectralBalance => "频谱平衡",
            Self::Hybrid => "混合跟随",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicTiltConfig {
    pub sample_rate_hz: f32,
    pub pivot_freq_hz: f32,
    pub base_tilt_db: f32,
    pub max_dynamic_tilt_db: f32,
    pub target_tilt_db: f32,
    pub threshold_db: f32,
    pub slope_ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub tilt_smooth_ms: f32,
    pub mix_ratio: f32,
    pub output_trim_db: f32,
    pub stereo_link: f32,
    pub loudness_weight_enabled: bool,
    pub bypassed: bool,
}

impl Default for DynamicTiltConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            pivot_freq_hz: 1_000.0,
            base_tilt_db: 0.0,
            max_dynamic_tilt_db: 6.0,
            target_tilt_db: 0.0,
            threshold_db: -24.0,
            slope_ratio: 0.5,
            attack_ms: 15.0,
            release_ms: 180.0,
            tilt_smooth_ms: 25.0,
            mix_ratio: 1.0,
            output_trim_db: 0.0,
            stereo_link: 1.0,
            loudness_weight_enabled: true,
            bypassed: false,
        }
    }
}

impl DynamicTiltConfig {
    pub fn validate(&self) -> Result<(), DynamicTiltError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicTiltError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate_hz * 0.45;
        if !self.pivot_freq_hz.is_finite()
            || self.pivot_freq_hz < 40.0
            || self.pivot_freq_hz > max_pivot
        {
            return Err(DynamicTiltError::InvalidPivotFreq);
        }
        if !self.base_tilt_db.is_finite()
            || self.base_tilt_db < MIN_BASE_TILT_DB
            || self.base_tilt_db > MAX_BASE_TILT_DB
        {
            return Err(DynamicTiltError::InvalidBaseTiltDb);
        }
        if !self.max_dynamic_tilt_db.is_finite()
            || self.max_dynamic_tilt_db < 0.0
            || self.max_dynamic_tilt_db > MAX_TILT_RANGE_DB
        {
            return Err(DynamicTiltError::InvalidTiltRange);
        }
        if !self.target_tilt_db.is_finite()
            || self.target_tilt_db < MIN_BASE_TILT_DB
            || self.target_tilt_db > MAX_BASE_TILT_DB
        {
            return Err(DynamicTiltError::InvalidTargetTiltDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicTiltError::InvalidThresholdDb);
        }
        if !self.slope_ratio.is_finite()
            || self.slope_ratio < MIN_SLOPE_RATIO
            || self.slope_ratio > MAX_SLOPE_RATIO
        {
            return Err(DynamicTiltError::InvalidSlopeRatio);
        }
        for time_ms in [self.attack_ms, self.release_ms, self.tilt_smooth_ms] {
            if !time_ms.is_finite() || !(MIN_TIME_MS..=MAX_TIME_MS).contains(&time_ms) {
                return Err(DynamicTiltError::InvalidTimeConstant);
            }
        }
        if !self.mix_ratio.is_finite() || self.mix_ratio < 0.0 || self.mix_ratio > 1.0 {
            return Err(DynamicTiltError::InvalidMixRatio);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(DynamicTiltError::InvalidOutputTrimDb);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DynamicTiltError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DynamicTiltTelemetry {
    pub loudness_db: f32,
    pub peak_db: f32,
    pub measured_tilt_db: f32,
    pub dynamic_tilt_db: f32,
    pub applied_tilt_db: f32,
    pub low_band_db: f32,
    pub high_band_db: f32,
    pub trim_gain_linear: f32,
    pub samples_processed: u64,
}

#[derive(Clone, Copy, Debug)]
struct BiquadCore {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadCore {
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

    fn set_low_shelf(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let clamped_gain = clamp_f32(gain_db, MIN_TILT_RANGE_DB, MAX_TILT_RANGE_DB);
        if abs_f32(clamped_gain) < 1.0e-4 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let a = pow10_f32(clamped_gain / 40.0);
        let w0 = TAU_F32 * clamp_f32(freq_hz, 20.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f32(w0);
        let safe_q = max_f32(q, 0.2);
        let alpha = sin_w0 / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let ap1 = a + 1.0;
        let am1 = a - 1.0;
        let a0 = ap1 + am1 * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / max_f32(abs_f32(a0), 1.0e-6);
        self.b0 = (a * (ap1 - am1 * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (2.0 * a * (am1 - ap1 * cos_w0)) * inv_a0;
        self.b2 = (a * (ap1 - am1 * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (-2.0 * (am1 + ap1 * cos_w0)) * inv_a0;
        self.a2 = (ap1 + am1 * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let clamped_gain = clamp_f32(gain_db, MIN_TILT_RANGE_DB, MAX_TILT_RANGE_DB);
        if abs_f32(clamped_gain) < 1.0e-4 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let a = pow10_f32(clamped_gain / 40.0);
        let w0 = TAU_F32 * clamp_f32(freq_hz, 20.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f32(w0);
        let safe_q = max_f32(q, 0.2);
        let alpha = sin_w0 / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f32(a) * alpha;
        let ap1 = a + 1.0;
        let am1 = a - 1.0;
        let a0 = ap1 - am1 * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / max_f32(abs_f32(a0), 1.0e-6);
        self.b0 = (a * (ap1 + am1 * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a * (am1 + ap1 * cos_w0)) * inv_a0;
        self.b2 = (a * (ap1 + am1 * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * (am1 - ap1 * cos_w0)) * inv_a0;
        self.a2 = (ap1 - am1 * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_high_pass(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32) {
        let w0 = TAU_F32 * clamp_f32(freq_hz, 15.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f32(w0);
        let alpha = sin_w0 / (2.0 * max_f32(q, 0.2));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / max_f32(abs_f32(a0), 1.0e-6);
        self.b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.b1 = (-(1.0 + cos_w0)) * inv_a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(self.b0 * x + self.z1);
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        y
    }

    fn coeffs(&self) -> [f32; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }

    fn magnitude_sq(&self, sample_rate_hz: f32, freq_hz: f32) -> f32 {
        let w = TAU_F32 * clamp_f32(freq_hz, 10.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let (s1, c1) = sin_cos_f32(w);
        let (s2, c2) = sin_cos_f32(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f32(den_re * den_re + den_im * den_im, 1.0e-12);
        num_sq / den_sq
    }
}

#[derive(Clone, Copy, Debug)]
struct LoudnessEnvelopeFollower {
    k_shelf: BiquadCore,
    k_hp: BiquadCore,
    energy: f32,
    peak: f32,
    attack_coeff: f32,
    release_coeff: f32,
    weight_enabled: bool,
}

impl LoudnessEnvelopeFollower {
    fn new(config: &DynamicTiltConfig) -> Self {
        let mut follower = Self {
            k_shelf: BiquadCore::identity(),
            k_hp: BiquadCore::identity(),
            energy: 0.0,
            peak: 0.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
            weight_enabled: config.loudness_weight_enabled,
        };
        follower.configure(config);
        follower
    }

    fn configure(&mut self, config: &DynamicTiltConfig) {
        self.weight_enabled = config.loudness_weight_enabled;
        self.attack_coeff = one_pole_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = one_pole_coeff(config.release_ms, config.sample_rate_hz);
        self.k_shelf
            .set_high_shelf(config.sample_rate_hz, 1_681.97, 0.707_106_77, 4.0);
        self.k_hp
            .set_high_pass(config.sample_rate_hz, 38.135, 0.500_327_05);
    }

    fn reset(&mut self) {
        self.k_shelf.reset();
        self.k_hp.reset();
        self.energy = 0.0;
        self.peak = 0.0;
    }

    #[inline]
    fn update(&mut self, sample: f32) -> (f32, f32) {
        let x = sanitize_sample(sample);
        let weighted = if self.weight_enabled {
            let s1 = self.k_shelf.process(x);
            self.k_hp.process(s1)
        } else {
            x
        };
        let inst_energy = sanitize_sample(weighted * weighted);
        let coeff = if inst_energy > self.energy {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.energy = sanitize_sample(coeff * self.energy + (1.0 - coeff) * inst_energy);
        let abs_peak = abs_f32(x);
        if abs_peak > self.peak {
            self.peak = abs_peak;
        } else {
            self.peak = sanitize_sample(
                self.release_coeff * self.peak + (1.0 - self.release_coeff) * abs_peak,
            );
        }
        (energy_to_db(self.energy), linear_to_db(self.peak))
    }
}

#[derive(Clone, Copy, Debug)]
struct SpectralSplitDetector {
    lp_coeff: f32,
    lp_state: f32,
    low_energy: f32,
    high_energy: f32,
    smooth_coeff: f32,
}

impl SpectralSplitDetector {
    fn new(config: &DynamicTiltConfig) -> Self {
        let mut detector = Self {
            lp_coeff: 0.9,
            lp_state: 0.0,
            low_energy: 0.0,
            high_energy: 0.0,
            smooth_coeff: 0.995,
        };
        detector.configure(config);
        detector
    }

    fn configure(&mut self, config: &DynamicTiltConfig) {
        let omega = TAU_F32 * config.pivot_freq_hz / config.sample_rate_hz;
        self.lp_coeff = clamp_f32(exp_f32(-omega), 0.01, 0.999);
        self.smooth_coeff = one_pole_coeff(config.release_ms, config.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
        self.low_energy = 0.0;
        self.high_energy = 0.0;
    }

    #[inline]
    fn update(&mut self, sample: f32) -> (f32, f32, f32) {
        let x = sanitize_sample(sample);
        self.lp_state = sanitize_sample(self.lp_coeff * self.lp_state + (1.0 - self.lp_coeff) * x);
        let low = self.lp_state;
        let high = x - low;
        let le = sanitize_sample(low * low);
        let he = sanitize_sample(high * high);
        self.low_energy =
            sanitize_sample(self.smooth_coeff * self.low_energy + (1.0 - self.smooth_coeff) * le);
        self.high_energy =
            sanitize_sample(self.smooth_coeff * self.high_energy + (1.0 - self.smooth_coeff) * he);
        let low_db = energy_to_db(self.low_energy);
        let high_db = energy_to_db(self.high_energy);
        let measured = if self.low_energy < 1.0e-9 && self.high_energy < 1.0e-9 {
            0.0
        } else {
            clamp_f32(high_db - low_db, MIN_TILT_RANGE_DB, MAX_TILT_RANGE_DB)
        };
        (low_db, high_db, measured)
    }
}

#[derive(Clone, Copy, Debug)]
struct TiltStagePair {
    low_shelf: BiquadCore,
    high_shelf: BiquadCore,
}

impl TiltStagePair {
    fn identity() -> Self {
        Self {
            low_shelf: BiquadCore::identity(),
            high_shelf: BiquadCore::identity(),
        }
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
    }

    fn set_tilt(&mut self, sample_rate_hz: f32, pivot_freq_hz: f32, tilt_db: f32) {
        let clamped = clamp_f32(tilt_db, MIN_TILT_RANGE_DB, MAX_TILT_RANGE_DB);
        let half = clamped * 0.5;
        self.low_shelf
            .set_low_shelf(sample_rate_hz, pivot_freq_hz, INV_SQRT2_F32, -half);
        self.high_shelf
            .set_high_shelf(sample_rate_hz, pivot_freq_hz, INV_SQRT2_F32, half);
    }

    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        let mid = self.low_shelf.process(sample);
        self.high_shelf.process(mid)
    }
}

pub struct DynamicSpectralTiltDsp {
    config: DynamicTiltConfig,
    mode: TiltMode,
    left_stage: TiltStagePair,
    right_stage: TiltStagePair,
    env_left: LoudnessEnvelopeFollower,
    env_right: LoudnessEnvelopeFollower,
    spec_left: SpectralSplitDetector,
    spec_right: SpectralSplitDetector,
    smoothed_tilt_db: f32,
    last_applied_tilt_db: f32,
    tilt_smooth_coeff: f32,
    trim_gain_linear: f32,
    telemetry: DynamicTiltTelemetry,
}

impl DynamicSpectralTiltDsp {
    pub fn new(config: DynamicTiltConfig) -> Result<Self, DynamicTiltError> {
        Self::with_mode(config, TiltMode::Hybrid)
    }

    pub fn with_mode(config: DynamicTiltConfig, mode: TiltMode) -> Result<Self, DynamicTiltError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            mode,
            left_stage: TiltStagePair::identity(),
            right_stage: TiltStagePair::identity(),
            env_left: LoudnessEnvelopeFollower::new(&config),
            env_right: LoudnessEnvelopeFollower::new(&config),
            spec_left: SpectralSplitDetector::new(&config),
            spec_right: SpectralSplitDetector::new(&config),
            smoothed_tilt_db: config.base_tilt_db,
            last_applied_tilt_db: config.base_tilt_db,
            tilt_smooth_coeff: one_pole_coeff(config.tilt_smooth_ms, config.sample_rate_hz),
            trim_gain_linear: db_to_linear(config.output_trim_db),
            telemetry: DynamicTiltTelemetry::default(),
        };
        dsp.refresh_tilt_filters(config.base_tilt_db);
        dsp.telemetry.applied_tilt_db = config.base_tilt_db;
        dsp.telemetry.trim_gain_linear = dsp.trim_gain_linear;
        Ok(dsp)
    }

    pub fn set_config(&mut self, config: DynamicTiltConfig) -> Result<(), DynamicTiltError> {
        config.validate()?;
        self.config = config;
        self.env_left.configure(&config);
        self.env_right.configure(&config);
        self.spec_left.configure(&config);
        self.spec_right.configure(&config);
        self.tilt_smooth_coeff = one_pole_coeff(config.tilt_smooth_ms, config.sample_rate_hz);
        self.trim_gain_linear = db_to_linear(config.output_trim_db);
        self.refresh_tilt_filters(self.smoothed_tilt_db);
        self.telemetry.trim_gain_linear = self.trim_gain_linear;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: TiltMode) {
        self.mode = mode;
    }

    pub fn config(&self) -> DynamicTiltConfig {
        self.config
    }

    pub fn mode(&self) -> TiltMode {
        self.mode
    }

    pub fn reset(&mut self) {
        self.left_stage.reset();
        self.right_stage.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.spec_left.reset();
        self.spec_right.reset();
        self.smoothed_tilt_db = self.config.base_tilt_db;
        self.last_applied_tilt_db = self.config.base_tilt_db;
        self.refresh_tilt_filters(self.config.base_tilt_db);
        self.telemetry = DynamicTiltTelemetry {
            loudness_db: MIN_DB,
            peak_db: MIN_DB,
            measured_tilt_db: 0.0,
            dynamic_tilt_db: 0.0,
            applied_tilt_db: self.config.base_tilt_db,
            low_band_db: MIN_DB,
            high_band_db: MIN_DB,
            trim_gain_linear: self.trim_gain_linear,
            samples_processed: 0,
        };
    }

    pub fn telemetry(&self) -> DynamicTiltTelemetry {
        self.telemetry
    }

    pub fn low_shelf_coeffs(&self) -> [f32; 5] {
        self.left_stage.low_shelf.coeffs()
    }

    pub fn high_shelf_coeffs(&self) -> [f32; 5] {
        self.left_stage.high_shelf.coeffs()
    }

    pub fn estimate_tilt_response_db(&self, freq_hz: f32) -> f32 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        let m_low = self
            .left_stage
            .low_shelf
            .magnitude_sq(self.config.sample_rate_hz, freq_hz);
        let m_high = self
            .left_stage
            .high_shelf
            .magnitude_sq(self.config.sample_rate_hz, freq_hz);
        energy_to_db(m_low * m_high)
    }

    fn refresh_tilt_filters(&mut self, tilt_db: f32) {
        self.left_stage.set_tilt(
            self.config.sample_rate_hz,
            self.config.pivot_freq_hz,
            tilt_db,
        );
        self.right_stage.set_tilt(
            self.config.sample_rate_hz,
            self.config.pivot_freq_hz,
            tilt_db,
        );
        self.last_applied_tilt_db = tilt_db;
    }

    fn compute_dynamic_tilt_db(&self, loudness_db: f32, measured_tilt_db: f32) -> f32 {
        let max_dyn = self.config.max_dynamic_tilt_db;
        match self.mode {
            TiltMode::StaticOnly => 0.0,
            TiltMode::LoudnessDriven => {
                let over_db = loudness_db - self.config.threshold_db;
                clamp_f32(over_db * self.config.slope_ratio, -max_dyn, max_dyn)
            }
            TiltMode::SpectralBalance => {
                let err_db = self.config.target_tilt_db - measured_tilt_db;
                clamp_f32(err_db * self.config.slope_ratio, -max_dyn, max_dyn)
            }
            TiltMode::Hybrid => {
                let over_db = loudness_db - self.config.threshold_db;
                let loud_term = over_db * self.config.slope_ratio * 0.5;
                let balance_term =
                    (self.config.target_tilt_db - measured_tilt_db) * self.config.slope_ratio * 0.5;
                clamp_f32(loud_term + balance_term, -max_dyn, max_dyn)
            }
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let (loudness_db, peak_db) = self.env_left.update(dry);
        let (low_db, high_db, measured_tilt_db) = self.spec_left.update(dry);
        let dynamic_tilt_db = self.compute_dynamic_tilt_db(loudness_db, measured_tilt_db);
        let target_total = clamp_f32(
            self.config.base_tilt_db + dynamic_tilt_db,
            MIN_TILT_RANGE_DB,
            MAX_TILT_RANGE_DB,
        );
        self.smoothed_tilt_db = sanitize_sample(
            self.tilt_smooth_coeff * self.smoothed_tilt_db
                + (1.0 - self.tilt_smooth_coeff) * target_total,
        );
        if abs_f32(self.smoothed_tilt_db - self.last_applied_tilt_db) > 1.0e-3 {
            self.refresh_tilt_filters(self.smoothed_tilt_db);
        }
        self.telemetry.loudness_db = loudness_db;
        self.telemetry.peak_db = peak_db;
        self.telemetry.low_band_db = low_db;
        self.telemetry.high_band_db = high_db;
        self.telemetry.measured_tilt_db = measured_tilt_db;
        self.telemetry.dynamic_tilt_db = dynamic_tilt_db;
        self.telemetry.applied_tilt_db = self.smoothed_tilt_db;
        self.telemetry.trim_gain_linear = self.trim_gain_linear;
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);

        if self.config.bypassed {
            return dry;
        }
        let wet = self.left_stage.process(dry);
        let mix = self.config.mix_ratio;
        let blended = dry * (1.0 - mix) + wet * mix;
        sanitize_sample(blended * self.trim_gain_linear)
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let (loud_l, peak_l) = self.env_left.update(dry_l);
        let (loud_r, peak_r) = self.env_right.update(dry_r);
        let (low_l, high_l, tilt_l) = self.spec_left.update(dry_l);
        let (low_r, high_r, tilt_r) = self.spec_right.update(dry_r);

        let link = self.config.stereo_link;
        let loud_avg = 0.5 * (loud_l + loud_r);
        let loud_max = max_f32(loud_l, loud_r);
        let loudness_db = loud_avg * (1.0 - link) + loud_max * link;
        let peak_db = max_f32(peak_l, peak_r);
        let low_db = 0.5 * (low_l + low_r);
        let high_db = 0.5 * (high_l + high_r);
        let measured_tilt_db = 0.5 * (tilt_l + tilt_r);

        let dynamic_tilt_db = self.compute_dynamic_tilt_db(loudness_db, measured_tilt_db);
        let target_total = clamp_f32(
            self.config.base_tilt_db + dynamic_tilt_db,
            MIN_TILT_RANGE_DB,
            MAX_TILT_RANGE_DB,
        );
        self.smoothed_tilt_db = sanitize_sample(
            self.tilt_smooth_coeff * self.smoothed_tilt_db
                + (1.0 - self.tilt_smooth_coeff) * target_total,
        );
        if abs_f32(self.smoothed_tilt_db - self.last_applied_tilt_db) > 1.0e-3 {
            self.refresh_tilt_filters(self.smoothed_tilt_db);
        }

        self.telemetry.loudness_db = loudness_db;
        self.telemetry.peak_db = peak_db;
        self.telemetry.low_band_db = low_db;
        self.telemetry.high_band_db = high_db;
        self.telemetry.measured_tilt_db = measured_tilt_db;
        self.telemetry.dynamic_tilt_db = dynamic_tilt_db;
        self.telemetry.applied_tilt_db = self.smoothed_tilt_db;
        self.telemetry.trim_gain_linear = self.trim_gain_linear;
        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);

        if self.config.bypassed {
            return (dry_l, dry_r);
        }
        let wet_l = self.left_stage.process(dry_l);
        let wet_r = self.right_stage.process(dry_r);
        let mix = self.config.mix_ratio;
        let out_l = sanitize_sample((dry_l * (1.0 - mix) + wet_l * mix) * self.trim_gain_linear);
        let out_r = sanitize_sample((dry_r * (1.0 - mix) + wet_r * mix) * self.trim_gain_linear);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        samples: &mut [f32],
    ) -> Result<DynamicTiltTelemetry, DynamicTiltError> {
        if samples.len() > MAX_BLOCK_SAMPLES {
            return Err(DynamicTiltError::BlockTooLarge);
        }
        for sample in samples.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
        Ok(self.telemetry)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<DynamicTiltTelemetry, DynamicTiltError> {
        if left.len() != right.len() {
            return Err(DynamicTiltError::InvalidChannelLayout);
        }
        if left.len() > MAX_BLOCK_SAMPLES {
            return Err(DynamicTiltError::BlockTooLarge);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(self.telemetry)
    }
}

pub fn compute_sample_rate_safe_pivot(sample_rate_hz: f32, desired_hz: f32) -> f32 {
    if !sample_rate_hz.is_finite() || sample_rate_hz < MIN_SAMPLE_RATE_HZ {
        return 1_000.0;
    }
    let max_pivot = sample_rate_hz * 0.45;
    clamp_f32(desired_hz, 40.0, max_pivot)
}

pub fn verify_zero_sample_delta(left: &[f32], right: &[f32], tolerance: f32) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let tol = max_f32(tolerance, 0.0);
    for idx in 0..left.len() {
        if abs_f32(left[idx] - right[idx]) > tol {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
