#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const LN2: f64 = core::f64::consts::LN_2;
const SQRT2: f64 = core::f64::consts::SQRT_2;
const MIN_LINEAR: f64 = 1.0e-6;
const MIN_DB: f64 = -120.0;
const BUTTERWORTH_Q: f64 = 0.7071067811865476;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VocalBreathSibilanceError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidFilterQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidGainRangeDb,
    InvalidTimeMs,
    InvalidWeight,
    InvalidSensitivity,
    BufferLengthMismatch,
    NonFiniteInput,
    EmptyInput,
}

impl fmt::Display for VocalBreathSibilanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => f.write_str("采样率无效，必须在 8000 Hz 至 384000 Hz 之间"),
            Self::InvalidCrossoverFrequency => {
                f.write_str("分频或检测频率无效，必须为有限正数且低于奈奎斯特频率")
            }
            Self::InvalidFilterQ => f.write_str("滤波器品质因数 Q 无效，必须在 0.2 至 8.0 之间"),
            Self::InvalidThresholdDb => f.write_str("阈值分贝值无效，必须为合法范围内的有限数值"),
            Self::InvalidRatio => f.write_str("压缩比无效，必须在 1.0 至 20.0 之间"),
            Self::InvalidGainRangeDb => f.write_str("增益衰减或补偿范围无效"),
            Self::InvalidTimeMs => f.write_str("启动、释放或保持时间常数无效"),
            Self::InvalidWeight => f.write_str("混合比例或底噪保留系数必须在 0.0 至 1.0 之间"),
            Self::InvalidSensitivity => f.write_str("呼吸检测灵敏度必须在 0.0 至 1.0 之间"),
            Self::BufferLengthMismatch => f.write_str("输入与输出缓冲区长度不一致"),
            Self::NonFiniteInput => f.write_str("检测到非有限音频采样值（NaN 或无穷大）"),
            Self::EmptyInput => f.write_str("音频输入缓冲区不能为空"),
        }
    }
}

impl Error for VocalBreathSibilanceError {}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut scaled = x;
    let mut factor = 1.0;
    while scaled >= 4.0 {
        scaled *= 0.25;
        factor *= 2.0;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        factor *= 0.5;
    }
    let mut est = 0.5 * (scaled + 1.0);
    for _ in 0..8 {
        est = 0.5 * (est + scaled / est);
    }
    est * factor
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k_float = clamped / LN2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    let mut pow2 = 1.0;
    if k > 0 {
        for _ in 0..k {
            pow2 *= 2.0;
        }
    } else if k < 0 {
        for _ in 0..(-k) {
            pow2 *= 0.5;
        }
    }
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return MIN_DB;
    }
    let mut m = x;
    let mut k = 0i32;
    while m > SQRT2 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 / SQRT2 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut series = 0.0;
    for n in 0..12 {
        let denom = (2 * n + 1) as f64;
        series += power / denom;
        power *= t2;
    }
    2.0 * series + (k as f64) * LN2
}

#[inline]
pub fn db_to_lin(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_DB {
        return 0.0;
    }
    exp_f64(db * (core::f64::consts::LN_10 / 20.0))
}

#[inline]
pub fn lin_to_db(lin: f64) -> f64 {
    if !lin.is_finite() || lin <= MIN_LINEAR {
        return MIN_DB;
    }
    20.0 * ln_f64(lin) / core::f64::consts::LN_10
}

fn reduce_angle(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let turns = (angle / two_pi) as i64;
    let mut r = angle - (turns as f64) * two_pi;
    while r > PI {
        r -= two_pi;
    }
    while r < -PI {
        r += two_pi;
    }
    r
}

fn sin_f64(angle: f64) -> f64 {
    let x = reduce_angle(angle);
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for n in 1..=9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
    }
    sum
}

fn cos_f64(angle: f64) -> f64 {
    let x = reduce_angle(angle);
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    for n in 1..=9 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
    }
    sum
}

fn time_ms_to_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = sample_rate_hz * time_ms * 0.001;
    exp_f64(-1.0 / max_f64(samples, 1.0))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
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

    fn design_lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn design_highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn design_bandpass(sample_rate_hz: f64, center_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * center_hz / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadState {
    s1: f64,
    s2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { s1: 0.0, s2: 0.0 }
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline]
    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.s1;
        self.s1 = coeffs.b1 * input - coeffs.a1 * out + self.s2;
        self.s2 = coeffs.b2 * input - coeffs.a2 * out;
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SibilanceSplitBank {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl SibilanceSplitBank {
    fn new(sample_rate_hz: f64, split_hz: f64) -> Self {
        Self {
            lp_coeffs: BiquadCoeffs::design_lowpass(sample_rate_hz, split_hz, BUTTERWORTH_Q),
            hp_coeffs: BiquadCoeffs::design_highpass(sample_rate_hz, split_hz, BUTTERWORTH_Q),
            lp_stage1: BiquadState::new(),
            lp_stage2: BiquadState::new(),
            hp_stage1: BiquadState::new(),
            hp_stage2: BiquadState::new(),
        }
    }

    fn update(&mut self, sample_rate_hz: f64, split_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::design_lowpass(sample_rate_hz, split_hz, BUTTERWORTH_Q);
        self.hp_coeffs = BiquadCoeffs::design_highpass(sample_rate_hz, split_hz, BUTTERWORTH_Q);
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64) {
        let lp_mid = self.lp_stage1.process(&self.lp_coeffs, input);
        let body = self.lp_stage2.process(&self.lp_coeffs, lp_mid);
        let hp_mid = self.hp_stage1.process(&self.hp_coeffs, input);
        let sibilance = self.hp_stage2.process(&self.hp_coeffs, hp_mid);
        (body, sibilance)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VocalBreathSibilanceConfig {
    pub sample_rate_hz: f64,
    pub breath_threshold_db: f64,
    pub breath_max_attenuation_db: f64,
    pub breath_sensitivity: f64,
    pub breath_attack_ms: f64,
    pub breath_release_ms: f64,
    pub breath_hold_ms: f64,
    pub breath_band_center_hz: f64,
    pub breath_band_q: f64,
    pub voiced_cutoff_hz: f64,
    pub sibilance_split_hz: f64,
    pub sibilance_threshold_db: f64,
    pub sibilance_ratio: f64,
    pub sibilance_max_reduction_db: f64,
    pub sibilance_attack_ms: f64,
    pub sibilance_release_ms: f64,
    pub sibilance_knee_db: f64,
    pub split_output_mix: f64,
    pub sibilance_solo_trim_db: f64,
    pub breath_floor_ratio: f64,
}

impl Default for VocalBreathSibilanceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            breath_threshold_db: -34.0,
            breath_max_attenuation_db: 18.0,
            breath_sensitivity: 0.72,
            breath_attack_ms: 4.0,
            breath_release_ms: 65.0,
            breath_hold_ms: 25.0,
            breath_band_center_hz: 2_600.0,
            breath_band_q: 0.85,
            voiced_cutoff_hz: 520.0,
            sibilance_split_hz: 5_500.0,
            sibilance_threshold_db: -24.0,
            sibilance_ratio: 4.0,
            sibilance_max_reduction_db: 12.0,
            sibilance_attack_ms: 1.2,
            sibilance_release_ms: 40.0,
            sibilance_knee_db: 3.0,
            split_output_mix: 1.0,
            sibilance_solo_trim_db: 0.0,
            breath_floor_ratio: 0.15,
        }
    }
}

impl VocalBreathSibilanceConfig {
    pub fn validate(&self) -> Result<(), VocalBreathSibilanceError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(VocalBreathSibilanceError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.48;
        if !self.breath_band_center_hz.is_finite()
            || self.breath_band_center_hz < 200.0
            || self.breath_band_center_hz >= nyquist
            || !self.voiced_cutoff_hz.is_finite()
            || self.voiced_cutoff_hz < 80.0
            || self.voiced_cutoff_hz >= self.breath_band_center_hz
            || !self.sibilance_split_hz.is_finite()
            || self.sibilance_split_hz < 1_000.0
            || self.sibilance_split_hz >= nyquist
        {
            return Err(VocalBreathSibilanceError::InvalidCrossoverFrequency);
        }
        if !self.breath_band_q.is_finite() || self.breath_band_q < 0.2 || self.breath_band_q > 8.0 {
            return Err(VocalBreathSibilanceError::InvalidFilterQ);
        }
        if !self.breath_threshold_db.is_finite()
            || self.breath_threshold_db < -80.0
            || self.breath_threshold_db > 0.0
            || !self.sibilance_threshold_db.is_finite()
            || self.sibilance_threshold_db < -60.0
            || self.sibilance_threshold_db > 0.0
        {
            return Err(VocalBreathSibilanceError::InvalidThresholdDb);
        }
        if !self.sibilance_ratio.is_finite()
            || self.sibilance_ratio < 1.0
            || self.sibilance_ratio > 20.0
        {
            return Err(VocalBreathSibilanceError::InvalidRatio);
        }
        if !self.breath_max_attenuation_db.is_finite()
            || self.breath_max_attenuation_db < 0.0
            || self.breath_max_attenuation_db > 48.0
            || !self.sibilance_max_reduction_db.is_finite()
            || self.sibilance_max_reduction_db < 0.0
            || self.sibilance_max_reduction_db > 36.0
            || !self.sibilance_knee_db.is_finite()
            || self.sibilance_knee_db < 0.0
            || self.sibilance_knee_db > 12.0
            || !self.sibilance_solo_trim_db.is_finite()
            || self.sibilance_solo_trim_db < -48.0
            || self.sibilance_solo_trim_db > 12.0
        {
            return Err(VocalBreathSibilanceError::InvalidGainRangeDb);
        }
        if !self.breath_attack_ms.is_finite()
            || self.breath_attack_ms < 0.2
            || self.breath_attack_ms > 100.0
            || !self.breath_release_ms.is_finite()
            || self.breath_release_ms < 5.0
            || self.breath_release_ms > 800.0
            || !self.breath_hold_ms.is_finite()
            || self.breath_hold_ms < 0.0
            || self.breath_hold_ms > 250.0
            || !self.sibilance_attack_ms.is_finite()
            || self.sibilance_attack_ms < 0.1
            || self.sibilance_attack_ms > 50.0
            || !self.sibilance_release_ms.is_finite()
            || self.sibilance_release_ms < 2.0
            || self.sibilance_release_ms > 500.0
        {
            return Err(VocalBreathSibilanceError::InvalidTimeMs);
        }
        if !self.split_output_mix.is_finite()
            || self.split_output_mix < 0.0
            || self.split_output_mix > 1.0
            || !self.breath_floor_ratio.is_finite()
            || self.breath_floor_ratio < 0.0
            || self.breath_floor_ratio > 1.0
        {
            return Err(VocalBreathSibilanceError::InvalidWeight);
        }
        if !self.breath_sensitivity.is_finite()
            || self.breath_sensitivity < 0.0
            || self.breath_sensitivity > 1.0
        {
            return Err(VocalBreathSibilanceError::InvalidSensitivity);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleOutput {
    pub processed: f64,
    pub body_component: f64,
    pub sibilance_component: f64,
    pub breath_gain_linear: f64,
    pub sibilance_gain_linear: f64,
    pub breath_confidence: f64,
    pub breath_active: bool,
    pub sibilance_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoSampleOutput {
    pub left: f64,
    pub right: f64,
    pub breath_gain_linear: f64,
    pub sibilance_gain_linear: f64,
    pub breath_confidence: f64,
    pub breath_active: bool,
    pub sibilance_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockTelemetry {
    pub frames_processed: usize,
    pub peak_breath_reduction_db: f64,
    pub peak_sibilance_reduction_db: f64,
    pub mean_breath_confidence: f64,
    pub breath_active_frames: usize,
    pub sibilance_active_frames: usize,
    pub input_rms_db: f64,
    pub output_rms_db: f64,
}

pub fn compute_soft_knee_gain_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_reduction_db: f64,
) -> f64 {
    if ratio <= 1.0 || max_reduction_db <= 0.0 || !level_db.is_finite() {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let delta = level_db - threshold_db;
    let raw_reduction = if knee_db <= 0.0 {
        if delta > 0.0 { delta * slope } else { 0.0 }
    } else if 2.0 * delta < -knee_db {
        0.0
    } else if 2.0 * delta > knee_db {
        delta * slope
    } else {
        let t = delta + 0.5 * knee_db;
        slope * t * t / (2.0 * knee_db)
    };
    -clamp_f64(raw_reduction, 0.0, max_reduction_db)
}

pub fn classify_breath_confidence(
    breath_env: f64,
    voiced_env: f64,
    full_env: f64,
    zcr_rate: f64,
    sensitivity: f64,
    threshold_db: f64,
) -> f64 {
    if full_env <= MIN_LINEAR {
        return 0.0;
    }
    let level_db = lin_to_db(full_env);
    let upper_gate = threshold_db + 16.0 * (0.5 + 0.5 * sensitivity);
    let lower_gate = threshold_db - 26.0;
    if level_db <= lower_gate {
        return 0.0;
    }
    let level_score = if level_db <= threshold_db {
        clamp_f64(
            (level_db - lower_gate) / max_f64(threshold_db - lower_gate, 1.0),
            0.0,
            1.0,
        )
    } else {
        clamp_f64(
            1.0 - (level_db - threshold_db) / max_f64(upper_gate - threshold_db, 1.0),
            0.0,
            1.0,
        )
    };
    if zcr_rate < 0.035 {
        return 0.0;
    }
    let ratio = breath_env / max_f64(voiced_env + 1.0e-5, 1.0e-5);
    let spectral_threshold = 0.65 + (1.0 - sensitivity) * 0.9;
    let spectral_score = clamp_f64(
        (ratio - spectral_threshold * 0.35) / max_f64(spectral_threshold, 0.1),
        0.0,
        1.0,
    );
    let zcr_score = clamp_f64((zcr_rate - 0.035) / 0.14, 0.0, 1.0);
    clamp_f64(
        level_score * (0.55 * spectral_score + 0.45 * zcr_score) * (0.75 + 0.55 * sensitivity),
        0.0,
        1.0,
    )
}

#[derive(Clone, Copy, Debug)]
struct DetectorCore {
    breath_bp_coeffs: BiquadCoeffs,
    voiced_lp_coeffs: BiquadCoeffs,
    breath_bp_state: BiquadState,
    voiced_lp_state: BiquadState,
    env_fast_coeff: f64,
    env_slow_coeff: f64,
    zcr_coeff: f64,
    breath_attack_coeff: f64,
    breath_release_coeff: f64,
    sibilance_attack_coeff: f64,
    sibilance_release_coeff: f64,
    breath_hold_samples: usize,
    breath_env: f64,
    voiced_env: f64,
    full_env: f64,
    sibilance_env: f64,
    zcr_rate: f64,
    prev_sample: f64,
    hold_counter: usize,
    breath_gain: f64,
    sibilance_gain: f64,
    sibilance_trim_lin: f64,
}

impl DetectorCore {
    fn new(config: &VocalBreathSibilanceConfig) -> Self {
        let mut core = Self {
            breath_bp_coeffs: BiquadCoeffs::identity(),
            voiced_lp_coeffs: BiquadCoeffs::identity(),
            breath_bp_state: BiquadState::new(),
            voiced_lp_state: BiquadState::new(),
            env_fast_coeff: 0.0,
            env_slow_coeff: 0.0,
            zcr_coeff: 0.0,
            breath_attack_coeff: 0.0,
            breath_release_coeff: 0.0,
            sibilance_attack_coeff: 0.0,
            sibilance_release_coeff: 0.0,
            breath_hold_samples: 0,
            breath_env: 0.0,
            voiced_env: 0.0,
            full_env: 0.0,
            sibilance_env: 0.0,
            zcr_rate: 0.0,
            prev_sample: 0.0,
            hold_counter: 0,
            breath_gain: 1.0,
            sibilance_gain: 1.0,
            sibilance_trim_lin: 1.0,
        };
        core.update(config);
        core
    }

    fn update(&mut self, config: &VocalBreathSibilanceConfig) {
        self.breath_bp_coeffs = BiquadCoeffs::design_bandpass(
            config.sample_rate_hz,
            config.breath_band_center_hz,
            config.breath_band_q,
        );
        self.voiced_lp_coeffs = BiquadCoeffs::design_lowpass(
            config.sample_rate_hz,
            config.voiced_cutoff_hz,
            BUTTERWORTH_Q,
        );
        self.env_fast_coeff = time_ms_to_coeff(config.sample_rate_hz, 3.5);
        self.env_slow_coeff = time_ms_to_coeff(config.sample_rate_hz, 16.0);
        self.zcr_coeff = time_ms_to_coeff(config.sample_rate_hz, 12.0);
        self.breath_attack_coeff = time_ms_to_coeff(config.sample_rate_hz, config.breath_attack_ms);
        self.breath_release_coeff =
            time_ms_to_coeff(config.sample_rate_hz, config.breath_release_ms);
        self.sibilance_attack_coeff =
            time_ms_to_coeff(config.sample_rate_hz, config.sibilance_attack_ms);
        self.sibilance_release_coeff =
            time_ms_to_coeff(config.sample_rate_hz, config.sibilance_release_ms);
        self.breath_hold_samples = (config.sample_rate_hz * config.breath_hold_ms * 0.001) as usize;
        self.sibilance_trim_lin = db_to_lin(config.sibilance_solo_trim_db);
    }

    fn reset(&mut self) {
        self.breath_bp_state.reset();
        self.voiced_lp_state.reset();
        self.breath_env = 0.0;
        self.voiced_env = 0.0;
        self.full_env = 0.0;
        self.sibilance_env = 0.0;
        self.zcr_rate = 0.0;
        self.prev_sample = 0.0;
        self.hold_counter = 0;
        self.breath_gain = 1.0;
        self.sibilance_gain = 1.0;
    }

    #[inline]
    fn step(
        &mut self,
        config: &VocalBreathSibilanceConfig,
        sidechain_sample: f64,
        sibilance_energy_sample: f64,
    ) -> (f64, f64, f64, bool, bool) {
        let breath_sig = self
            .breath_bp_state
            .process(&self.breath_bp_coeffs, sidechain_sample);
        let voiced_sig = self
            .voiced_lp_state
            .process(&self.voiced_lp_coeffs, sidechain_sample);

        let full_abs = abs_f64(sidechain_sample);
        let breath_abs = abs_f64(breath_sig);
        let voiced_abs = abs_f64(voiced_sig);
        let sib_abs = abs_f64(sibilance_energy_sample);

        self.full_env =
            self.env_slow_coeff * self.full_env + (1.0 - self.env_slow_coeff) * full_abs;
        self.breath_env =
            self.env_fast_coeff * self.breath_env + (1.0 - self.env_fast_coeff) * breath_abs;
        self.voiced_env =
            self.env_fast_coeff * self.voiced_env + (1.0 - self.env_fast_coeff) * voiced_abs;
        self.sibilance_env =
            self.env_fast_coeff * self.sibilance_env + (1.0 - self.env_fast_coeff) * sib_abs;

        let crossed = if (sidechain_sample >= 0.0 && self.prev_sample < 0.0)
            || (sidechain_sample < 0.0 && self.prev_sample >= 0.0)
        {
            1.0
        } else {
            0.0
        };
        self.prev_sample = sidechain_sample;
        self.zcr_rate = self.zcr_coeff * self.zcr_rate + (1.0 - self.zcr_coeff) * crossed;

        let confidence = classify_breath_confidence(
            self.breath_env,
            self.voiced_env,
            self.full_env,
            self.zcr_rate,
            config.breath_sensitivity,
            config.breath_threshold_db,
        );

        let breath_active = if confidence >= 0.42 {
            self.hold_counter = self.breath_hold_samples;
            true
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            true
        } else {
            false
        };

        let min_breath_gain = max_f64(
            db_to_lin(-config.breath_max_attenuation_db),
            config.breath_floor_ratio,
        );
        let target_breath_gain = if breath_active {
            let depth = clamp_f64(confidence, 0.35, 1.0);
            1.0 - depth * (1.0 - min_breath_gain)
        } else {
            1.0
        };
        let b_coeff = if target_breath_gain < self.breath_gain {
            self.breath_attack_coeff
        } else {
            self.breath_release_coeff
        };
        self.breath_gain = b_coeff * self.breath_gain + (1.0 - b_coeff) * target_breath_gain;

        let sib_level_db = lin_to_db(self.sibilance_env);
        let sib_gain_db = compute_soft_knee_gain_db(
            sib_level_db,
            config.sibilance_threshold_db,
            config.sibilance_ratio,
            config.sibilance_knee_db,
            config.sibilance_max_reduction_db,
        );
        let target_sib_gain = db_to_lin(sib_gain_db);
        let s_coeff = if target_sib_gain < self.sibilance_gain {
            self.sibilance_attack_coeff
        } else {
            self.sibilance_release_coeff
        };
        self.sibilance_gain = s_coeff * self.sibilance_gain + (1.0 - s_coeff) * target_sib_gain;
        let sibilance_active = sib_gain_db < -0.15;

        (
            self.breath_gain,
            self.sibilance_gain,
            confidence,
            breath_active,
            sibilance_active,
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VocalBreathSibilanceProcessor {
    config: VocalBreathSibilanceConfig,
    split_bank: SibilanceSplitBank,
    detector: DetectorCore,
}

impl VocalBreathSibilanceProcessor {
    pub fn new(config: VocalBreathSibilanceConfig) -> Result<Self, VocalBreathSibilanceError> {
        config.validate()?;
        Ok(Self {
            split_bank: SibilanceSplitBank::new(config.sample_rate_hz, config.sibilance_split_hz),
            detector: DetectorCore::new(&config),
            config,
        })
    }

    pub fn update_config(
        &mut self,
        config: VocalBreathSibilanceConfig,
    ) -> Result<(), VocalBreathSibilanceError> {
        config.validate()?;
        self.config = config;
        self.split_bank
            .update(config.sample_rate_hz, config.sibilance_split_hz);
        self.detector.update(&config);
        Ok(())
    }

    pub fn config(&self) -> &VocalBreathSibilanceConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.split_bank.reset();
        self.detector.reset();
    }

    pub fn last_breath_gain_db(&self) -> f64 {
        lin_to_db(self.detector.breath_gain)
    }

    pub fn last_sibilance_gain_db(&self) -> f64 {
        lin_to_db(self.detector.sibilance_gain)
    }

    pub fn process_sample(
        &mut self,
        input: f64,
    ) -> Result<SampleOutput, VocalBreathSibilanceError> {
        if !input.is_finite() {
            return Err(VocalBreathSibilanceError::NonFiniteInput);
        }
        let (body, sibilance) = self.split_bank.split(input);
        let (breath_gain, sib_gain, confidence, breath_active, sibilance_active) =
            self.detector.step(&self.config, input, sibilance);

        let body_out = body * breath_gain;
        let sib_out = sibilance * breath_gain * sib_gain * self.detector.sibilance_trim_lin;
        let wet = body_out + sib_out;
        let mix = self.config.split_output_mix;
        let processed = input * (1.0 - mix) + wet * mix;

        Ok(SampleOutput {
            processed,
            body_component: body_out,
            sibilance_component: sib_out,
            breath_gain_linear: breath_gain,
            sibilance_gain_linear: sib_gain,
            breath_confidence: confidence,
            breath_active,
            sibilance_active,
        })
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<BlockTelemetry, VocalBreathSibilanceError> {
        if input.is_empty() {
            return Err(VocalBreathSibilanceError::EmptyInput);
        }
        if input.len() != output.len() {
            return Err(VocalBreathSibilanceError::BufferLengthMismatch);
        }
        let mut peak_breath_red = 0.0;
        let mut peak_sib_red = 0.0;
        let mut conf_sum = 0.0;
        let mut breath_frames = 0usize;
        let mut sib_frames = 0usize;
        let mut in_sq = 0.0;
        let mut out_sq = 0.0;

        for (x, y) in input.iter().zip(output.iter_mut()) {
            let res = self.process_sample(*x)?;
            *y = res.processed;
            peak_breath_red = max_f64(peak_breath_red, -lin_to_db(res.breath_gain_linear));
            peak_sib_red = max_f64(peak_sib_red, -lin_to_db(res.sibilance_gain_linear));
            conf_sum += res.breath_confidence;
            if res.breath_active {
                breath_frames += 1;
            }
            if res.sibilance_active {
                sib_frames += 1;
            }
            in_sq += x * x;
            out_sq += res.processed * res.processed;
        }
        let count = input.len() as f64;
        Ok(BlockTelemetry {
            frames_processed: input.len(),
            peak_breath_reduction_db: peak_breath_red,
            peak_sibilance_reduction_db: peak_sib_red,
            mean_breath_confidence: conf_sum / count,
            breath_active_frames: breath_frames,
            sibilance_active_frames: sib_frames,
            input_rms_db: lin_to_db(sqrt_f64(in_sq / count)),
            output_rms_db: lin_to_db(sqrt_f64(out_sq / count)),
        })
    }

    pub fn process_split_block(
        &mut self,
        input: &[f64],
        body_out: &mut [f64],
        sibilance_out: &mut [f64],
    ) -> Result<BlockTelemetry, VocalBreathSibilanceError> {
        if input.is_empty() {
            return Err(VocalBreathSibilanceError::EmptyInput);
        }
        if input.len() != body_out.len() || input.len() != sibilance_out.len() {
            return Err(VocalBreathSibilanceError::BufferLengthMismatch);
        }
        let mut peak_breath_red = 0.0;
        let mut peak_sib_red = 0.0;
        let mut conf_sum = 0.0;
        let mut breath_frames = 0usize;
        let mut sib_frames = 0usize;
        let mut in_sq = 0.0;
        let mut out_sq = 0.0;

        for ((x, b), s) in input
            .iter()
            .zip(body_out.iter_mut())
            .zip(sibilance_out.iter_mut())
        {
            let res = self.process_sample(*x)?;
            *b = res.body_component;
            *s = res.sibilance_component;
            peak_breath_red = max_f64(peak_breath_red, -lin_to_db(res.breath_gain_linear));
            peak_sib_red = max_f64(peak_sib_red, -lin_to_db(res.sibilance_gain_linear));
            conf_sum += res.breath_confidence;
            if res.breath_active {
                breath_frames += 1;
            }
            if res.sibilance_active {
                sib_frames += 1;
            }
            in_sq += x * x;
            let recombined = res.body_component + res.sibilance_component;
            out_sq += recombined * recombined;
        }
        let count = input.len() as f64;
        Ok(BlockTelemetry {
            frames_processed: input.len(),
            peak_breath_reduction_db: peak_breath_red,
            peak_sibilance_reduction_db: peak_sib_red,
            mean_breath_confidence: conf_sum / count,
            breath_active_frames: breath_frames,
            sibilance_active_frames: sib_frames,
            input_rms_db: lin_to_db(sqrt_f64(in_sq / count)),
            output_rms_db: lin_to_db(sqrt_f64(out_sq / count)),
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoVocalBreathSibilanceProcessor {
    config: VocalBreathSibilanceConfig,
    left_bank: SibilanceSplitBank,
    right_bank: SibilanceSplitBank,
    detector: DetectorCore,
}

impl StereoVocalBreathSibilanceProcessor {
    pub fn new(config: VocalBreathSibilanceConfig) -> Result<Self, VocalBreathSibilanceError> {
        config.validate()?;
        Ok(Self {
            left_bank: SibilanceSplitBank::new(config.sample_rate_hz, config.sibilance_split_hz),
            right_bank: SibilanceSplitBank::new(config.sample_rate_hz, config.sibilance_split_hz),
            detector: DetectorCore::new(&config),
            config,
        })
    }

    pub fn update_config(
        &mut self,
        config: VocalBreathSibilanceConfig,
    ) -> Result<(), VocalBreathSibilanceError> {
        config.validate()?;
        self.config = config;
        self.left_bank
            .update(config.sample_rate_hz, config.sibilance_split_hz);
        self.right_bank
            .update(config.sample_rate_hz, config.sibilance_split_hz);
        self.detector.update(&config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_bank.reset();
        self.right_bank.reset();
        self.detector.reset();
    }

    pub fn process_stereo_sample(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<StereoSampleOutput, VocalBreathSibilanceError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(VocalBreathSibilanceError::NonFiniteInput);
        }
        let (left_body, left_sib) = self.left_bank.split(left);
        let (right_body, right_sib) = self.right_bank.split(right);

        let linked_full = if abs_f64(left) >= abs_f64(right) {
            left
        } else {
            right
        };
        let linked_sib = if abs_f64(left_sib) >= abs_f64(right_sib) {
            left_sib
        } else {
            right_sib
        };

        let (breath_gain, sib_gain, confidence, breath_active, sibilance_active) =
            self.detector.step(&self.config, linked_full, linked_sib);

        let trim = self.detector.sibilance_trim_lin;
        let mix = self.config.split_output_mix;
        let wet_l = left_body * breath_gain + left_sib * breath_gain * sib_gain * trim;
        let wet_r = right_body * breath_gain + right_sib * breath_gain * sib_gain * trim;

        Ok(StereoSampleOutput {
            left: left * (1.0 - mix) + wet_l * mix,
            right: right * (1.0 - mix) + wet_r * mix,
            breath_gain_linear: breath_gain,
            sibilance_gain_linear: sib_gain,
            breath_confidence: confidence,
            breath_active,
            sibilance_active,
        })
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<BlockTelemetry, VocalBreathSibilanceError> {
        if left_in.is_empty() {
            return Err(VocalBreathSibilanceError::EmptyInput);
        }
        let n = left_in.len();
        if right_in.len() != n || left_out.len() != n || right_out.len() != n {
            return Err(VocalBreathSibilanceError::BufferLengthMismatch);
        }
        let mut peak_breath_red = 0.0;
        let mut peak_sib_red = 0.0;
        let mut conf_sum = 0.0;
        let mut breath_frames = 0usize;
        let mut sib_frames = 0usize;
        let mut in_sq = 0.0;
        let mut out_sq = 0.0;

        for i in 0..n {
            let res = self.process_stereo_sample(left_in[i], right_in[i])?;
            left_out[i] = res.left;
            right_out[i] = res.right;
            peak_breath_red = max_f64(peak_breath_red, -lin_to_db(res.breath_gain_linear));
            peak_sib_red = max_f64(peak_sib_red, -lin_to_db(res.sibilance_gain_linear));
            conf_sum += res.breath_confidence;
            if res.breath_active {
                breath_frames += 1;
            }
            if res.sibilance_active {
                sib_frames += 1;
            }
            in_sq += 0.5 * (left_in[i] * left_in[i] + right_in[i] * right_in[i]);
            out_sq += 0.5 * (res.left * res.left + res.right * res.right);
        }
        let count = n as f64;
        Ok(BlockTelemetry {
            frames_processed: n,
            peak_breath_reduction_db: peak_breath_red,
            peak_sibilance_reduction_db: peak_sib_red,
            mean_breath_confidence: conf_sum / count,
            breath_active_frames: breath_frames,
            sibilance_active_frames: sib_frames,
            input_rms_db: lin_to_db(sqrt_f64(in_sq / count)),
            output_rms_db: lin_to_db(sqrt_f64(out_sq / count)),
        })
    }
}

#[cfg(test)]
mod tests;
