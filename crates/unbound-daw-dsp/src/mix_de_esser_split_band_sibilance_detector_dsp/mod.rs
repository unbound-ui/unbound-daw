#![cfg_attr(not(test), no_std)]

use core::fmt;

const TWO_PI_F64: f64 = 6.283_185_307_179_586;
const HALF_PI_F64: f64 = 1.570_796_326_794_896_6;
const QUARTER_PI_F64: f64 = 0.785_398_163_397_448_3;
const INV_HALF_PI_F64: f64 = 0.636_619_772_367_581_4;
const LN_2_F64: f64 = 0.693_147_180_559_945_3;
const INV_LN_2_F64: f64 = 1.442_695_040_888_963_4;
const LN_10_F64: f64 = 2.302_585_092_994_046;
const INV_LN_10_F64: f64 = 0.434_294_481_903_251_8;
const SQRT_2_F64: f64 = 1.414_213_562_373_095_1;
const INV_SQRT_2_F64: f64 = 0.707_106_781_186_547_5;
const SILENCE_ENERGY_FLOOR: f64 = 1.0e-12;
const LEVEL_DB_FLOOR: f64 = -120.0;
const EPS_ENERGY: f64 = 1.0e-18;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_DETECTOR_FREQ: f64 = 2_000.0;
const MAX_DETECTOR_FREQ: f64 = 16_000.0;
const MIN_DETECTOR_Q: f64 = 0.4;
const MAX_DETECTOR_Q: f64 = 12.0;
const MIN_SPLIT_FREQ: f64 = 1_000.0;
const MAX_SPLIT_FREQ: f64 = 12_000.0;
const MIN_REL_THRESHOLD_DB: f64 = -24.0;
const MAX_REL_THRESHOLD_DB: f64 = 12.0;
const MIN_MAX_REDUCTION_DB: f64 = 0.0;
const MAX_MAX_REDUCTION_DB: f64 = 24.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 50.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 500.0;
const MIN_ENERGY_WINDOW_MS: f64 = 1.0;
const MAX_ENERGY_WINDOW_MS: f64 = 100.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MAX_SAMPLE_MAGNITUDE: f64 = 64.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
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
    min_f64(max_f64(x, lo), hi)
}

#[inline]
fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    clamp_f64(x, -MAX_SAMPLE_MAGNITUDE, MAX_SAMPLE_MAGNITUDE)
}

#[inline]
fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    if !y.is_finite() || y <= 0.0 {
        y = x;
    }
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn sin_cos_poly(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))));
    (s, c)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let cycles = round_to_i64(x / TWO_PI_F64);
    let wrapped = x - (cycles as f64) * TWO_PI_F64;
    let q = round_to_i64(wrapped * INV_HALF_PI_F64);
    let mut r = wrapped - (q as f64) * HALF_PI_F64;
    if r > QUARTER_PI_F64 {
        r = clamp_f64(r, -HALF_PI_F64, HALF_PI_F64);
    }
    let (s, c) = sin_cos_poly(r);
    let quadrant = q.rem_euclid(4);
    match quadrant {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e300 } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = round_to_i64(clamped * INV_LN_2_F64);
    let r = clamped - (k as f64) * LN_2_F64;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0 + r * (1.0 / 40_320.0 + r / 362_880.0))))))));
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    p * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let mut v = x;
    let mut e_adj: i64 = 0;
    if v < 2.225_073_858_507_201_4e-308 {
        v *= 18_014_398_509_481_984.0;
        e_adj -= 54;
    }
    let bits = v.to_bits();
    let mut e = (((bits >> 52) & 0x7ff) as i64) - 1023 + e_adj;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT_2_F64 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = 1.0
        + t2 * (1.0 / 3.0
            + t2 * (1.0 / 5.0
                + t2 * (1.0 / 7.0 + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0 + t2 / 13.0)))));
    (e as f64) * LN_2_F64 + 2.0 * t * series
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10_F64
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

#[inline]
fn energy_to_db(energy: f64) -> f64 {
    if !energy.is_finite() || energy <= EPS_ENERGY {
        return LEVEL_DB_FLOOR;
    }
    max_f64(10.0 * log10_f64(energy), LEVEL_DB_FLOOR)
}

#[inline]
fn one_pole_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    let time_s = max_f64(time_ms * 0.001, 1.0e-6);
    let alpha = 1.0 - exp_f64(-1.0 / (time_s * sample_rate));
    clamp_f64(alpha, 0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidDetectorFrequency,
    InvalidDetectorQ,
    InvalidSplitFrequency,
    InvalidRelativeThreshold,
    InvalidMaxReduction,
    InvalidRatio,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidEnergyWindowMs,
    InvalidMix,
    BlockLengthMismatch,
}

impl DeEsserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 至 384000 Hz 之间。",
            Self::InvalidDetectorFrequency => {
                "齿音检测中心频率无效：必须位于 2000 至 16000 Hz 且低于奈奎斯特频率的 0.45 倍。"
            }
            Self::InvalidDetectorQ => {
                "齿音检测带通 Q 值无效：必须为有限值且位于 0.4 至 12.0 之间。"
            }
            Self::InvalidSplitFrequency => {
                "分频点频率无效：必须位于 1000 至 12000 Hz 且低于奈奎斯特频率的 0.45 倍。"
            }
            Self::InvalidRelativeThreshold => {
                "相对阈值无效：必须为有限值且位于 -24.0 至 +12.0 dB 之间。"
            }
            Self::InvalidMaxReduction => {
                "最大衰减深度无效：必须为有限值且位于 0.0 至 24.0 dB 之间。"
            }
            Self::InvalidRatio => "压缩比率无效：必须为有限值且位于 1.0 至 20.0 之间。",
            Self::InvalidAttackMs => "起音时间无效：必须为有限值且位于 0.05 至 50.0 ms 之间。",
            Self::InvalidReleaseMs => "释放时间无效：必须为有限值且位于 5.0 至 500.0 ms 之间。",
            Self::InvalidEnergyWindowMs => {
                "能量检测窗口无效：必须为有限值且位于 1.0 至 100.0 ms 之间。"
            }
            Self::InvalidMix => "干湿比参数无效：必须为有限值且位于 0.0 至 1.0 之间。",
            Self::BlockLengthMismatch => "左右声道缓冲区长度不一致，无法执行立体声块处理。",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttenuationMode {
    Wideband,
    SplitBand,
}

impl AttenuationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Wideband => "宽带衰减",
            Self::SplitBand => "分频段衰减",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainListenMode {
    Normal,
    Sidechain,
    Delta,
}

impl SidechainListenMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常输出",
            Self::Sidechain => "监听侧链",
            Self::Delta => "监听差值",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate: f64,
    pub detector_freq_hz: f64,
    pub detector_q: f64,
    pub split_freq_hz: f64,
    pub relative_threshold_db: f64,
    pub max_reduction_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub energy_window_ms: f64,
    pub mix: f64,
    pub mode: AttenuationMode,
    pub listen: SidechainListenMode,
    pub bypassed: bool,
}

impl DeEsserConfig {
    pub fn default_vocal_48k() -> Self {
        Self {
            sample_rate: 48_000.0,
            detector_freq_hz: 6_500.0,
            detector_q: 2.2,
            split_freq_hz: 4_200.0,
            relative_threshold_db: -6.0,
            max_reduction_db: 10.0,
            ratio: 4.0,
            attack_ms: 0.8,
            release_ms: 60.0,
            energy_window_ms: 8.0,
            mix: 1.0,
            mode: AttenuationMode::SplitBand,
            listen: SidechainListenMode::Normal,
            bypassed: false,
        }
    }

    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let max_valid_freq = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.detector_freq_hz.is_finite()
            || self.detector_freq_hz < MIN_DETECTOR_FREQ
            || self.detector_freq_hz > MAX_DETECTOR_FREQ
            || self.detector_freq_hz >= max_valid_freq
        {
            return Err(DeEsserError::InvalidDetectorFrequency);
        }
        if !self.detector_q.is_finite()
            || self.detector_q < MIN_DETECTOR_Q
            || self.detector_q > MAX_DETECTOR_Q
        {
            return Err(DeEsserError::InvalidDetectorQ);
        }
        if !self.split_freq_hz.is_finite()
            || self.split_freq_hz < MIN_SPLIT_FREQ
            || self.split_freq_hz > MAX_SPLIT_FREQ
            || self.split_freq_hz >= max_valid_freq
        {
            return Err(DeEsserError::InvalidSplitFrequency);
        }
        if !self.relative_threshold_db.is_finite()
            || self.relative_threshold_db < MIN_REL_THRESHOLD_DB
            || self.relative_threshold_db > MAX_REL_THRESHOLD_DB
        {
            return Err(DeEsserError::InvalidRelativeThreshold);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(DeEsserError::InvalidMaxReduction);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeEsserError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        if !self.energy_window_ms.is_finite()
            || self.energy_window_ms < MIN_ENERGY_WINDOW_MS
            || self.energy_window_ms > MAX_ENERGY_WINDOW_MS
        {
            return Err(DeEsserError::InvalidEnergyWindowMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DeEsserError::InvalidMix);
        }
        Ok(())
    }
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self::default_vocal_48k()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserTelemetry {
    pub sidechain_level_db: f64,
    pub broadband_level_db: f64,
    pub energy_ratio_db: f64,
    pub target_reduction_db: f64,
    pub active_reduction_db: f64,
    pub gain_linear: f64,
    pub sibilance_detected: bool,
    pub reduction_clamped: bool,
    pub processed_frames: u64,
    pub clamped_frames: u64,
}

impl Default for DeEsserTelemetry {
    fn default() -> Self {
        Self {
            sidechain_level_db: LEVEL_DB_FLOOR,
            broadband_level_db: LEVEL_DB_FLOOR,
            energy_ratio_db: LEVEL_DB_FLOOR,
            target_reduction_db: 0.0,
            active_reduction_db: 0.0,
            gain_linear: 1.0,
            sibilance_detected: false,
            reduction_clamped: false,
            processed_frames: 0,
            clamped_frames: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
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

    fn bandpass_constant_peak(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let (sn, cs) = sin_cos_f64(omega);
        let alpha = sn / (2.0 * max_f64(q, 0.01));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: -2.0 * cs * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_lowpass(sample_rate: f64, freq_hz: f64) -> Self {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let (sn, cs) = sin_cos_f64(omega);
        let alpha = sn * INV_SQRT_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cs = 1.0 - cs;
        Self {
            b0: 0.5 * one_minus_cs * inv_a0,
            b1: one_minus_cs * inv_a0,
            b2: 0.5 * one_minus_cs * inv_a0,
            a1: -2.0 * cs * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_highpass(sample_rate: f64, freq_hz: f64) -> Self {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let (sn, cs) = sin_cos_f64(omega);
        let alpha = sn * INV_SQRT_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cs = 1.0 + cs;
        Self {
            b0: 0.5 * one_plus_cs * inv_a0,
            b1: -one_plus_cs * inv_a0,
            b2: 0.5 * one_plus_cs * inv_a0,
            a1: -2.0 * cs * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if abs_f64(self.z1) < 1.0e-30 {
            self.z1 = 0.0;
        }
        if abs_f64(self.z2) < 1.0e-30 {
            self.z2 = 0.0;
        }
        sanitize_sample(y)
    }
}

#[derive(Clone, Copy, Debug)]
struct Lr4Crossover {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl Lr4Crossover {
    fn new(sample_rate: f64, split_freq_hz: f64) -> Self {
        let lp = Biquad::butterworth_lowpass(sample_rate, split_freq_hz);
        let hp = Biquad::butterworth_highpass(sample_rate, split_freq_hz);
        Self {
            lp1: lp,
            lp2: lp,
            hp1: hp,
            hp2: hp,
        }
    }

    fn update(&mut self, sample_rate: f64, split_freq_hz: f64) {
        let lp = Biquad::butterworth_lowpass(sample_rate, split_freq_hz);
        let hp = Biquad::butterworth_highpass(sample_rate, split_freq_hz);
        self.lp1.set_coeffs_from(&lp);
        self.lp2.set_coeffs_from(&lp);
        self.hp1.set_coeffs_from(&hp);
        self.hp2.set_coeffs_from(&hp);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Clone, Copy, Debug)]
struct EnergyTracker {
    state: f64,
    alpha: f64,
}

impl EnergyTracker {
    fn new(window_ms: f64, sample_rate: f64) -> Self {
        Self {
            state: 0.0,
            alpha: one_pole_coeff(window_ms, sample_rate),
        }
    }

    fn update_coeff(&mut self, window_ms: f64, sample_rate: f64) {
        self.alpha = one_pole_coeff(window_ms, sample_rate);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn push(&mut self, energy: f64) -> f64 {
        let clean = if energy.is_finite() && energy > 0.0 {
            energy
        } else {
            0.0
        };
        self.state += self.alpha * (clean - self.state);
        if self.state < 1.0e-30 {
            self.state = 0.0;
        }
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct ReductionEnvelope {
    current_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl ReductionEnvelope {
    fn new(attack_ms: f64, release_ms: f64, sample_rate: f64) -> Self {
        Self {
            current_db: 0.0,
            attack_coeff: one_pole_coeff(attack_ms, sample_rate),
            release_coeff: one_pole_coeff(release_ms, sample_rate),
        }
    }

    fn update_coeffs(&mut self, attack_ms: f64, release_ms: f64, sample_rate: f64) {
        self.attack_coeff = one_pole_coeff(attack_ms, sample_rate);
        self.release_coeff = one_pole_coeff(release_ms, sample_rate);
    }

    fn reset(&mut self) {
        self.current_db = 0.0;
    }

    #[inline]
    fn step(&mut self, target_db: f64, max_reduction_db: f64) -> f64 {
        let clamped_target = clamp_f64(target_db, 0.0, max_reduction_db);
        let coeff = if clamped_target > self.current_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.current_db += coeff * (clamped_target - self.current_db);
        self.current_db = clamp_f64(self.current_db, 0.0, max_reduction_db);
        if self.current_db < 1.0e-9 && clamped_target == 0.0 {
            self.current_db = 0.0;
        }
        self.current_db
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SplitBandDeEsser {
    config: DeEsserConfig,
    sc_left: Biquad,
    sc_right: Biquad,
    xo_left: Lr4Crossover,
    xo_right: Lr4Crossover,
    sib_energy: EnergyTracker,
    broad_energy: EnergyTracker,
    envelope: ReductionEnvelope,
    telemetry: DeEsserTelemetry,
}

impl SplitBandDeEsser {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let sc = Biquad::bandpass_constant_peak(
            config.sample_rate,
            config.detector_freq_hz,
            config.detector_q,
        );
        let xo = Lr4Crossover::new(config.sample_rate, config.split_freq_hz);
        Ok(Self {
            sc_left: sc,
            sc_right: sc,
            xo_left: xo,
            xo_right: xo,
            sib_energy: EnergyTracker::new(config.energy_window_ms, config.sample_rate),
            broad_energy: EnergyTracker::new(config.energy_window_ms, config.sample_rate),
            envelope: ReductionEnvelope::new(
                config.attack_ms,
                config.release_ms,
                config.sample_rate,
            ),
            telemetry: DeEsserTelemetry::default(),
            config,
        })
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        let rate_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-6;
        let sc = Biquad::bandpass_constant_peak(
            config.sample_rate,
            config.detector_freq_hz,
            config.detector_q,
        );
        self.sc_left.set_coeffs_from(&sc);
        self.sc_right.set_coeffs_from(&sc);
        self.xo_left
            .update(config.sample_rate, config.split_freq_hz);
        self.xo_right
            .update(config.sample_rate, config.split_freq_hz);
        self.sib_energy
            .update_coeff(config.energy_window_ms, config.sample_rate);
        self.broad_energy
            .update_coeff(config.energy_window_ms, config.sample_rate);
        self.envelope
            .update_coeffs(config.attack_ms, config.release_ms, config.sample_rate);
        self.config = config;
        if rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_left.reset();
        self.sc_right.reset();
        self.xo_left.reset();
        self.xo_right.reset();
        self.sib_energy.reset();
        self.broad_energy.reset();
        self.envelope.reset();
        self.telemetry = DeEsserTelemetry::default();
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn compute_relative_ratio_db(sib_energy: f64, broad_energy: f64) -> f64 {
        if !broad_energy.is_finite() || broad_energy <= SILENCE_ENERGY_FLOOR {
            return LEVEL_DB_FLOOR;
        }
        let clean_sib = if sib_energy.is_finite() && sib_energy > 0.0 {
            sib_energy
        } else {
            0.0
        };
        let ratio = clean_sib / max_f64(broad_energy, EPS_ENERGY);
        if ratio <= EPS_ENERGY {
            return LEVEL_DB_FLOOR;
        }
        clamp_f64(10.0 * log10_f64(ratio), LEVEL_DB_FLOOR, 40.0)
    }

    pub fn compute_target_reduction_db(
        energy_ratio_db: f64,
        relative_threshold_db: f64,
        ratio: f64,
        max_reduction_db: f64,
    ) -> (f64, bool) {
        if !energy_ratio_db.is_finite() || max_reduction_db <= 0.0 || ratio <= 1.0 {
            return (0.0, false);
        }
        let overshoot_db = energy_ratio_db - relative_threshold_db;
        if overshoot_db <= 0.0 {
            return (0.0, false);
        }
        let slope = 1.0 - (1.0 / ratio);
        let raw_reduction = overshoot_db * slope;
        if raw_reduction > max_reduction_db {
            (max_reduction_db, true)
        } else {
            (raw_reduction, false)
        }
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);

        let sc_l = self.sc_left.process(dry_l);
        let sc_r = self.sc_right.process(dry_r);

        let inst_sib = 0.5 * (sc_l * sc_l + sc_r * sc_r);
        let inst_broad = 0.5 * (dry_l * dry_l + dry_r * dry_r);

        let smooth_sib = self.sib_energy.push(inst_sib);
        let smooth_broad = self.broad_energy.push(inst_broad);

        let ratio_db = Self::compute_relative_ratio_db(smooth_sib, smooth_broad);
        let (target_gr_db, clamped) = if self.config.bypassed {
            (0.0, false)
        } else {
            Self::compute_target_reduction_db(
                ratio_db,
                self.config.relative_threshold_db,
                self.config.ratio,
                self.config.max_reduction_db,
            )
        };

        let active_gr_db = if self.config.bypassed {
            self.envelope.step(0.0, self.config.max_reduction_db)
        } else {
            self.envelope
                .step(target_gr_db, self.config.max_reduction_db)
        };

        let gain = db_to_linear(-active_gr_db);

        let (wet_l, wet_r) = match self.config.mode {
            AttenuationMode::Wideband => (dry_l * gain, dry_r * gain),
            AttenuationMode::SplitBand => {
                let (low_l, high_l) = self.xo_left.split(dry_l);
                let (low_r, high_r) = self.xo_right.split(dry_r);
                (low_l + high_l * gain, low_r + high_r * gain)
            }
        };

        let mix = self.config.mix;
        let out_l_normal = dry_l + mix * (wet_l - dry_l);
        let out_r_normal = dry_r + mix * (wet_r - dry_r);

        let (out_l, out_r) = if self.config.bypassed {
            (dry_l, dry_r)
        } else {
            match self.config.listen {
                SidechainListenMode::Normal => (out_l_normal, out_r_normal),
                SidechainListenMode::Sidechain => (sc_l, sc_r),
                SidechainListenMode::Delta => (dry_l - out_l_normal, dry_r - out_r_normal),
            }
        };

        let sibilance_detected = smooth_broad > SILENCE_ENERGY_FLOOR
            && ratio_db > self.config.relative_threshold_db
            && !self.config.bypassed;

        self.telemetry.sidechain_level_db = energy_to_db(smooth_sib);
        self.telemetry.broadband_level_db = energy_to_db(smooth_broad);
        self.telemetry.energy_ratio_db = ratio_db;
        self.telemetry.target_reduction_db = target_gr_db;
        self.telemetry.active_reduction_db = active_gr_db;
        self.telemetry.gain_linear = gain;
        self.telemetry.sibilance_detected = sibilance_detected;
        self.telemetry.reduction_clamped = clamped;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if clamped {
            self.telemetry.clamped_frames = self.telemetry.clamped_frames.saturating_add(1);
        }

        (sanitize_sample(out_l), sanitize_sample(out_r))
    }

    pub fn process_mono(&mut self, sample: f64) -> f64 {
        let (out_l, _) = self.process_frame(sample, sample);
        out_l
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<DeEsserTelemetry, DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BlockLengthMismatch);
        }
        let len = left.len();
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.telemetry)
    }

    pub fn process_stereo_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<DeEsserTelemetry, DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BlockLengthMismatch);
        }
        let len = left.len();
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
            idx += 1;
        }
        Ok(self.telemetry)
    }

    pub fn process_mono_block(&mut self, samples: &mut [f64]) -> DeEsserTelemetry {
        let len = samples.len();
        let mut idx = 0;
        while idx < len {
            samples[idx] = self.process_mono(samples[idx]);
            idx += 1;
        }
        self.telemetry
    }

    pub fn is_biquad_unity_helper_ok() -> bool {
        let mut id = Biquad::identity();
        let y = id.process(0.25);
        abs_f64(y - 0.25) < 1.0e-12
    }

    pub fn approx_db_to_linear(db: f64) -> f64 {
        db_to_linear(db)
    }

    pub fn approx_energy_to_db(energy: f64) -> f64 {
        energy_to_db(energy)
    }

    pub fn approx_sqrt(x: f64) -> f64 {
        sqrt_f64(x)
    }

    pub fn approx_sin_cos(x: f64) -> (f64, f64) {
        sin_cos_f64(x)
    }
}

#[cfg(test)]
mod tests;
