#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const TAU_F64: f64 = 6.28318530717958647692;
const LN_2_F64: f64 = 0.69314718055994530942;
const INV_LN_2_F64: f64 = 1.44269504088896340736;
const LN_10_F64: f64 = 2.30258509299404568402;
const SQRT_HALF_F64: f64 = 0.70710678118654752440;
const ADAA_EPSILON_F64: f64 = 1.0e-5;
const DENORMAL_FLOOR_F64: f64 = 1.0e-24;
const MIN_RAIL_FLOOR: f64 = 0.25;
const MIN_AUTO_GAIN_DB: f64 = -24.0;
const MAX_AUTO_GAIN_DB: f64 = 18.0;
const RMS_FLOOR_F64: f64 = 1.0e-6;
const OUTPUT_SAFETY_LIMIT_F64: f64 = 8.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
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
fn flush_denormal_f64(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample_f64(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal_f64(x)
    } else {
        0.0
    }
}

pub fn sqrt_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut idx = 0_u8;
    while idx < 6 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

pub fn exp_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { 1.0e300 };
    }
    if x <= -708.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return 1.0e300;
    }
    let scaled = x * INV_LN_2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.6666666666666666e-1
                    + r * (4.1666666666666664e-2
                        + r * (8.333333333333333e-3
                            + r * (1.388888888888889e-3
                                + r * (1.984126984126984e-4
                                    + r * (2.48015873015873e-5 + r * 2.755731922398589e-6))))))));
    poly * f64::from_bits(((k + 1023) as u64) << 52)
}

pub fn ln_approx_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -708.0;
    }
    let bits = x.to_bits();
    let mut exponent = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mut mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mantissa < SQRT_HALF_F64 {
        mantissa *= 2.0;
        exponent -= 1;
    } else if mantissa > 2.0 * SQRT_HALF_F64 {
        mantissa *= 0.5;
        exponent += 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut denom = 3.0;
    let mut idx = 0_u8;
    while idx < 7 {
        term *= t2;
        sum += term / denom;
        denom += 2.0;
        idx += 1;
    }
    2.0 * sum + (exponent as f64) * LN_2_F64
}

pub fn tanh_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    let ax = abs_f64(x);
    if ax >= 18.0 {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    let e = exp_approx_f64(-2.0 * ax);
    let mag = (1.0 - e) / (1.0 + e);
    if x.is_sign_negative() { -mag } else { mag }
}

pub fn ln_cosh_approx_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = abs_f64(x);
    if ax >= 20.0 {
        return ax - LN_2_F64;
    }
    ax + ln_approx_f64(1.0 + exp_approx_f64(-2.0 * ax)) - LN_2_F64
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    exp_approx_f64(db * (LN_10_F64 / 20.0))
}

pub fn linear_to_db_f64(linear: f64) -> f64 {
    20.0 * ln_approx_f64(max_f64(abs_f64(linear), 1.0e-12)) / LN_10_F64
}

fn one_pole_coeff(time_ms: f64, sr: f64) -> f64 {
    clamp_f64(
        1.0 - exp_approx_f64(-1.0 / max_f64(time_ms * 0.001 * sr, 1.0e-6)),
        0.0,
        1.0,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeDspError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidStaticBias,
    InvalidAsymmetry,
    InvalidBiasDriftDepth,
    InvalidBiasTimeConstant,
    InvalidSagDepth,
    InvalidSagTimeConstant,
    InvalidSagRailFloor,
    InvalidDcBlockerFrequency,
    InvalidAutoGainStrength,
    InvalidAutoGainSmoothing,
    InvalidOutputTrimDb,
    InvalidWetMix,
    StereoLengthMismatch,
}

impl fmt::Display for TriodeDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限数值且位于 8000 Hz 至 768000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益无效：必须为有限数值且位于 -12 dB 至 48 dB 之间",
            Self::InvalidStaticBias => "静态阴极偏置无效：必须为有限数值且位于 -0.85 至 0.85 之间",
            Self::InvalidAsymmetry => "栅流非对称系数无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidBiasDriftDepth => {
                "动态偏置漂移深度无效：必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidBiasTimeConstant => {
                "阴极偏置时间常数无效：必须为有限数值且位于 0.1 ms 至 5000 ms 之间"
            }
            Self::InvalidSagDepth => "电源电压下陷深度无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSagTimeConstant => {
                "电源下陷时间常数无效：必须为有限数值且位于 0.1 ms 至 5000 ms 之间"
            }
            Self::InvalidSagRailFloor => {
                "最小高压轨比例无效：必须为有限数值且位于 0.25 至 0.98 之间"
            }
            Self::InvalidDcBlockerFrequency => {
                "隔直高通截止频率无效：必须为有限数值且位于 2 Hz 至 120 Hz 之间且低于奈奎斯特频率"
            }
            Self::InvalidAutoGainStrength => {
                "自动电平补偿强度无效：必须为有限数值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidAutoGainSmoothing => {
                "自动电平补偿平滑时间无效：必须为有限数值且位于 0.1 ms 至 5000 ms 之间"
            }
            Self::InvalidOutputTrimDb => {
                "输出微调增益无效：必须为有限数值且位于 -24 dB 至 24 dB 之间"
            }
            Self::InvalidWetMix => "干湿混合比例无效：必须为有限数值且位于 0.0 至 1.0 之间",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

impl Error for TriodeDspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeModel {
    Triode12Ax7,
    Triode6Sn7,
    Triode300B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AdaaMode {
    Disabled,
    #[default]
    FirstOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TriodeCurveProfile {
    pos_knee_base: f64,
    neg_knee_base: f64,
    grid_threshold: f64,
    grid_conductance: f64,
    bias_shift_scale: f64,
    sag_load_scale: f64,
}

impl TriodeModel {
    fn profile(self) -> TriodeCurveProfile {
        let (p, n, gt, gc, bs, sl) = match self {
            Self::Triode12Ax7 => (1.45, 0.78, 0.22, 0.42, 0.48, 0.85),
            Self::Triode6Sn7 => (1.18, 0.86, 0.34, 0.30, 0.35, 0.95),
            Self::Triode300B => (1.32, 0.72, 0.28, 0.36, 0.42, 1.15),
        };
        TriodeCurveProfile {
            pos_knee_base: p,
            neg_knee_base: n,
            grid_threshold: gt,
            grid_conductance: gc,
            bias_shift_scale: bs,
            sag_load_scale: sl,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeConfig {
    pub sample_rate_hz: f64,
    pub model: TriodeModel,
    pub adaa_mode: AdaaMode,
    pub drive_db: f64,
    pub static_bias: f64,
    pub asymmetry: f64,
    pub bias_drift_depth: f64,
    pub bias_attack_ms: f64,
    pub bias_release_ms: f64,
    pub sag_depth: f64,
    pub sag_attack_ms: f64,
    pub sag_release_ms: f64,
    pub min_rail_ratio: f64,
    pub dc_blocker_hz: f64,
    pub auto_gain_enabled: bool,
    pub auto_gain_strength: f64,
    pub auto_gain_smoothing_ms: f64,
    pub output_trim_db: f64,
    pub wet_mix: f64,
}

impl Default for TriodeConfig {
    fn default() -> Self {
        Self::preset_12ax7(48_000.0)
    }
}

impl TriodeConfig {
    pub fn preset_12ax7(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            model: TriodeModel::Triode12Ax7,
            adaa_mode: AdaaMode::FirstOrder,
            drive_db: 12.0,
            static_bias: 0.14,
            asymmetry: 0.65,
            bias_drift_depth: 0.45,
            bias_attack_ms: 4.5,
            bias_release_ms: 85.0,
            sag_depth: 0.32,
            sag_attack_ms: 14.0,
            sag_release_ms: 160.0,
            min_rail_ratio: 0.45,
            dc_blocker_hz: 15.0,
            auto_gain_enabled: true,
            auto_gain_strength: 0.85,
            auto_gain_smoothing_ms: 120.0,
            output_trim_db: 0.0,
            wet_mix: 1.0,
        }
    }

    pub fn preset_6sn7(sample_rate_hz: f64) -> Self {
        Self {
            model: TriodeModel::Triode6Sn7,
            drive_db: 8.0,
            static_bias: 0.09,
            asymmetry: 0.45,
            bias_drift_depth: 0.28,
            sag_depth: 0.22,
            min_rail_ratio: 0.55,
            dc_blocker_hz: 12.0,
            ..Self::preset_12ax7(sample_rate_hz)
        }
    }

    pub fn preset_300b(sample_rate_hz: f64) -> Self {
        Self {
            model: TriodeModel::Triode300B,
            drive_db: 10.0,
            static_bias: 0.16,
            asymmetry: 0.72,
            bias_drift_depth: 0.38,
            sag_depth: 0.48,
            sag_attack_ms: 10.0,
            sag_release_ms: 220.0,
            min_rail_ratio: 0.40,
            ..Self::preset_12ax7(sample_rate_hz)
        }
    }

    pub fn validate(&self) -> Result<(), TriodeDspError> {
        use TriodeDspError as E;
        let s = self;
        let dc_hi = if 0.45 * s.sample_rate_hz < 120.0 {
            0.45 * s.sample_rate_hz
        } else {
            120.0
        };
        let ok = |v: f64, lo: f64, hi: f64, e: E| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(e)
            }
        };
        ok(s.sample_rate_hz, 8_000.0, 768_000.0, E::InvalidSampleRate)?;
        ok(s.drive_db, -12.0, 48.0, E::InvalidDriveDb)?;
        ok(s.static_bias, -0.85, 0.85, E::InvalidStaticBias)?;
        ok(s.asymmetry, 0.0, 1.0, E::InvalidAsymmetry)?;
        ok(s.bias_drift_depth, 0.0, 1.0, E::InvalidBiasDriftDepth)?;
        ok(s.bias_attack_ms, 0.1, 5_000.0, E::InvalidBiasTimeConstant)?;
        ok(s.bias_release_ms, 0.1, 5_000.0, E::InvalidBiasTimeConstant)?;
        ok(s.sag_depth, 0.0, 1.0, E::InvalidSagDepth)?;
        ok(s.sag_attack_ms, 0.1, 5_000.0, E::InvalidSagTimeConstant)?;
        ok(s.sag_release_ms, 0.1, 5_000.0, E::InvalidSagTimeConstant)?;
        ok(
            s.min_rail_ratio,
            MIN_RAIL_FLOOR,
            0.98,
            E::InvalidSagRailFloor,
        )?;
        ok(s.dc_blocker_hz, 2.0, dc_hi, E::InvalidDcBlockerFrequency)?;
        ok(s.auto_gain_strength, 0.0, 1.0, E::InvalidAutoGainStrength)?;
        ok(
            s.auto_gain_smoothing_ms,
            0.1,
            5_000.0,
            E::InvalidAutoGainSmoothing,
        )?;
        ok(s.output_trim_db, -24.0, 24.0, E::InvalidOutputTrimDb)?;
        ok(s.wet_mix, 0.0, 1.0, E::InvalidWetMix)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeTelemetry {
    pub input_rms: f64,
    pub output_rms: f64,
    pub rail_voltage_ratio: f64,
    pub sag_db: f64,
    pub cathode_bias_shift: f64,
    pub auto_gain_db: f64,
    pub peak_output: f64,
    pub processed_samples: u64,
    pub adaa_fallback_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTriodeTelemetry {
    pub left: TriodeTelemetry,
    pub right: TriodeTelemetry,
    pub shared_rail_voltage_ratio: f64,
    pub shared_sag_db: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct AsymmetricAdaaCore {
    k_pos: f64,
    k_neg: f64,
    grid_threshold: f64,
    grid_conductance: f64,
    prev_u: f64,
    prev_f1: f64,
    initialized: bool,
    fallback_count: u64,
}

impl AsymmetricAdaaCore {
    fn update(&mut self, p: TriodeCurveProfile, asymmetry: f64) {
        let a = clamp_f64(asymmetry, 0.0, 1.0);
        let mid = 0.5 * (p.pos_knee_base + p.neg_knee_base);
        self.k_pos = max_f64(mid + a * (p.pos_knee_base - mid) + 0.35 * a, 0.2);
        self.k_neg = max_f64(mid + a * (p.neg_knee_base - mid) - 0.12 * a, 0.2);
        self.grid_threshold = p.grid_threshold;
        self.grid_conductance = p.grid_conductance * (0.25 + 0.75 * a);
    }

    fn reset(&mut self) {
        self.prev_u = 0.0;
        self.prev_f1 = 0.0;
        self.initialized = false;
        self.fallback_count = 0;
    }

    #[inline]
    fn eval_f0(&self, u: f64) -> f64 {
        if u >= 0.0 {
            let base = tanh_approx_f64(self.k_pos * u) / self.k_pos;
            let ex = max_f64(u - self.grid_threshold, 0.0);
            let gc = self.grid_conductance * tanh_approx_f64(ex * 1.5) / (1.0 + 0.5 * self.k_pos);
            base - 0.25 * gc
        } else {
            tanh_approx_f64(self.k_neg * u) / self.k_neg
        }
    }

    #[inline]
    fn eval_f1(&self, u: f64) -> f64 {
        if u >= 0.0 {
            let base = ln_cosh_approx_f64(self.k_pos * u) / (self.k_pos * self.k_pos);
            let ex = max_f64(u - self.grid_threshold, 0.0);
            let gf = if ex > 0.0 {
                (self.grid_conductance / (1.0 + 0.5 * self.k_pos))
                    * (ln_cosh_approx_f64(1.5 * ex) / 1.5)
            } else {
                0.0
            };
            base - 0.25 * gf
        } else {
            ln_cosh_approx_f64(self.k_neg * u) / (self.k_neg * self.k_neg)
        }
    }

    fn process(&mut self, u: f64, mode: AdaaMode) -> f64 {
        let f1_now = self.eval_f1(u);
        if mode == AdaaMode::Disabled || !self.initialized {
            self.prev_u = u;
            self.prev_f1 = f1_now;
            self.initialized = true;
            return self.eval_f0(u);
        }
        let du = u - self.prev_u;
        let out = if abs_f64(du) < ADAA_EPSILON_F64 {
            self.fallback_count = self.fallback_count.saturating_add(1);
            self.eval_f0(0.5 * (u + self.prev_u))
        } else {
            (f1_now - self.prev_f1) / du
        };
        self.prev_u = u;
        self.prev_f1 = f1_now;
        out
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PowerSupplySagEngine {
    load_env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    sag_depth: f64,
    min_rail_ratio: f64,
    load_scale: f64,
    rail_ratio: f64,
}

impl PowerSupplySagEngine {
    fn new(c: &TriodeConfig, p: TriodeCurveProfile) -> Self {
        let mut s = Self {
            rail_ratio: 1.0,
            ..Self::default()
        };
        s.update(c, p);
        s
    }

    fn update(&mut self, c: &TriodeConfig, p: TriodeCurveProfile) {
        self.attack_coeff = one_pole_coeff(c.sag_attack_ms, c.sample_rate_hz);
        self.release_coeff = one_pole_coeff(c.sag_release_ms, c.sample_rate_hz);
        self.sag_depth = c.sag_depth;
        self.min_rail_ratio = c.min_rail_ratio;
        self.load_scale = p.sag_load_scale;
    }

    fn reset(&mut self) {
        self.load_env = 0.0;
        self.rail_ratio = 1.0;
    }

    fn process_load(&mut self, inst_load: f64) -> f64 {
        let draw = tanh_approx_f64(inst_load * self.load_scale);
        let coeff = if draw > self.load_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.load_env = flush_denormal_f64(self.load_env + coeff * (draw - self.load_env));
        self.rail_ratio = clamp_f64(
            1.0 - self.sag_depth * self.load_env,
            self.min_rail_ratio,
            1.0,
        );
        self.rail_ratio
    }

    fn sag_db(&self) -> f64 {
        linear_to_db_f64(self.rail_ratio)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TriodeChannelCore {
    shaper: AsymmetricAdaaCore,
    bias_env: f64,
    bias_atk: f64,
    bias_rel: f64,
    bias_thresh: f64,
    bias_depth: f64,
    bias_scale: f64,
    bias_shift: f64,
    dc_pole: f64,
    dc_prev_x: f64,
    dc_prev_y: f64,
    ag_enabled: bool,
    ag_strength: f64,
    ag_rms_coeff: f64,
    ag_gain_coeff: f64,
    ag_static: f64,
    ag_in_ms: f64,
    ag_out_ms: f64,
    ag_gain: f64,
    meter_in_ms: f64,
    meter_out_ms: f64,
    meter_coeff: f64,
    peak_output: f64,
    processed_samples: u64,
    drive_lin: f64,
    output_trim_lin: f64,
    wet_mix: f64,
    static_bias: f64,
    adaa_mode: AdaaMode,
}

impl TriodeChannelCore {
    fn new(c: &TriodeConfig) -> Self {
        let mut core = Self::default();
        core.update_config(c);
        core.ag_gain = if core.ag_enabled { core.ag_static } else { 1.0 };
        core
    }

    fn update_config(&mut self, c: &TriodeConfig) {
        let p = c.model.profile();
        self.shaper.update(p, c.asymmetry);
        self.bias_atk = one_pole_coeff(c.bias_attack_ms, c.sample_rate_hz);
        self.bias_rel = one_pole_coeff(c.bias_release_ms, c.sample_rate_hz);
        self.bias_thresh = p.grid_threshold;
        self.bias_depth = c.bias_drift_depth;
        self.bias_scale = p.bias_shift_scale;
        let omega = TAU_F64 * c.dc_blocker_hz / c.sample_rate_hz;
        self.dc_pole = clamp_f64(exp_approx_f64(-omega), 0.85, 0.99995);
        self.ag_enabled = c.auto_gain_enabled;
        self.ag_strength = c.auto_gain_strength;
        self.ag_rms_coeff = one_pole_coeff(
            max_f64(c.auto_gain_smoothing_ms * 0.5, 5.0),
            c.sample_rate_hz,
        );
        self.ag_gain_coeff = one_pole_coeff(c.auto_gain_smoothing_ms, c.sample_rate_hz);
        let nom_out = tanh_approx_f64(0.25 * db_to_linear_f64(c.drive_db));
        let ratio = if nom_out > 1.0e-5 {
            0.25 / nom_out
        } else {
            1.0
        };
        let clamped = clamp_f64(
            ratio,
            db_to_linear_f64(MIN_AUTO_GAIN_DB),
            db_to_linear_f64(MAX_AUTO_GAIN_DB),
        );
        self.ag_static = 1.0 + self.ag_strength * (clamped - 1.0);
        self.meter_coeff = one_pole_coeff(50.0, c.sample_rate_hz);
        self.drive_lin = db_to_linear_f64(c.drive_db);
        self.output_trim_lin = db_to_linear_f64(c.output_trim_db);
        self.wet_mix = c.wet_mix;
        self.static_bias = c.static_bias;
        self.adaa_mode = c.adaa_mode;
    }

    fn reset(&mut self) {
        self.shaper.reset();
        self.bias_env = 0.0;
        self.bias_shift = 0.0;
        self.dc_prev_x = 0.0;
        self.dc_prev_y = 0.0;
        self.ag_in_ms = 0.0;
        self.ag_out_ms = 0.0;
        self.ag_gain = if self.ag_enabled { self.ag_static } else { 1.0 };
        self.meter_in_ms = 0.0;
        self.meter_out_ms = 0.0;
        self.peak_output = 0.0;
        self.processed_samples = 0;
    }

    fn process_with_rail(&mut self, input: f64, rail_ratio: f64) -> f64 {
        let dry = sanitize_sample_f64(input);
        let driven = dry * self.drive_lin;
        let pos_grid = max_f64(driven + self.static_bias - self.bias_thresh, 0.0);
        let load = tanh_approx_f64(pos_grid + 0.18 * abs_f64(driven));
        let b_coeff = if load > self.bias_env {
            self.bias_atk
        } else {
            self.bias_rel
        };
        self.bias_env = flush_denormal_f64(self.bias_env + b_coeff * (load - self.bias_env));
        self.bias_shift = -self.bias_depth * self.bias_scale * self.bias_env;
        let eff_bias = clamp_f64(self.static_bias + self.bias_shift, -0.95, 0.95);

        let safe_rail = max_f64(rail_ratio, MIN_RAIL_FLOOR);
        let u = driven / safe_rail + eff_bias;
        let shaped = self.shaper.process(u, self.adaa_mode);
        let plate = (shaped - self.shaper.eval_f0(self.static_bias)) * safe_rail;

        let blocked = flush_denormal_f64(plate - self.dc_prev_x + self.dc_pole * self.dc_prev_y);
        self.dc_prev_x = plate;
        self.dc_prev_y = blocked;

        self.ag_in_ms =
            flush_denormal_f64(self.ag_in_ms + self.ag_rms_coeff * (dry * dry - self.ag_in_ms));
        self.ag_out_ms = flush_denormal_f64(
            self.ag_out_ms + self.ag_rms_coeff * (blocked * blocked - self.ag_out_ms),
        );
        let comp = if !self.ag_enabled || self.ag_strength <= 0.0 {
            self.ag_gain = 1.0;
            blocked
        } else {
            let in_rms = sqrt_approx_f64(self.ag_in_ms);
            let out_rms = sqrt_approx_f64(self.ag_out_ms);
            let target = if in_rms > RMS_FLOOR_F64 && out_rms > RMS_FLOOR_F64 {
                let dyn_r = clamp_f64(
                    in_rms / out_rms,
                    db_to_linear_f64(MIN_AUTO_GAIN_DB),
                    db_to_linear_f64(MAX_AUTO_GAIN_DB),
                );
                1.0 + self.ag_strength * (dyn_r - 1.0)
            } else {
                self.ag_static
            };
            self.ag_gain =
                flush_denormal_f64(self.ag_gain + self.ag_gain_coeff * (target - self.ag_gain));
            blocked * self.ag_gain
        };

        let mixed = dry * (1.0 - self.wet_mix) + comp * self.wet_mix;
        let out = flush_denormal_f64(clamp_f64(
            mixed * self.output_trim_lin,
            -OUTPUT_SAFETY_LIMIT_F64,
            OUTPUT_SAFETY_LIMIT_F64,
        ));
        self.meter_in_ms = flush_denormal_f64(
            self.meter_in_ms + self.meter_coeff * (dry * dry - self.meter_in_ms),
        );
        self.meter_out_ms = flush_denormal_f64(
            self.meter_out_ms + self.meter_coeff * (out * out - self.meter_out_ms),
        );
        let abs_out = abs_f64(out);
        if abs_out > self.peak_output {
            self.peak_output = abs_out;
        }
        self.processed_samples = self.processed_samples.saturating_add(1);
        out
    }

    fn telemetry(&self, rail_ratio: f64, sag_db: f64) -> TriodeTelemetry {
        TriodeTelemetry {
            input_rms: sqrt_approx_f64(self.meter_in_ms),
            output_rms: sqrt_approx_f64(self.meter_out_ms),
            rail_voltage_ratio: rail_ratio,
            sag_db,
            cathode_bias_shift: self.bias_shift,
            auto_gain_db: linear_to_db_f64(self.ag_gain),
            peak_output: self.peak_output,
            processed_samples: self.processed_samples,
            adaa_fallback_count: self.shaper.fallback_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TubeTriodeWaveshaperDsp {
    config: TriodeConfig,
    channel: TriodeChannelCore,
    sag: PowerSupplySagEngine,
}

impl TubeTriodeWaveshaperDsp {
    pub fn new(config: TriodeConfig) -> Result<Self, TriodeDspError> {
        config.validate()?;
        let profile = config.model.profile();
        Ok(Self {
            channel: TriodeChannelCore::new(&config),
            sag: PowerSupplySagEngine::new(&config, profile),
            config,
        })
    }

    pub fn set_config(&mut self, config: TriodeConfig) -> Result<(), TriodeDspError> {
        config.validate()?;
        let profile = config.model.profile();
        self.channel.update_config(&config);
        self.sag.update(&config, profile);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &TriodeConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.channel.reset();
        self.sag.reset();
    }

    pub fn process_sample_f64(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample_f64(input);
        let rail = self.sag.process_load(abs_f64(dry * self.channel.drive_lin));
        self.channel.process_with_rail(dry, rail)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> f32 {
        self.process_sample_f64(f64::from(input)) as f32
    }

    pub fn process_block_f64(&mut self, buffer: &mut [f64]) {
        for s in buffer {
            *s = self.process_sample_f64(*s);
        }
    }

    pub fn process_block_f32(&mut self, buffer: &mut [f32]) {
        for s in buffer {
            *s = self.process_sample_f32(*s);
        }
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        self.channel
            .telemetry(self.sag.rail_ratio, self.sag.sag_db())
    }

    pub fn static_transfer_sample(&self, input: f64) -> f64 {
        let dry = sanitize_sample_f64(input);
        let u = dry * self.channel.drive_lin + self.channel.static_bias;
        self.channel.shaper.eval_f0(u) - self.channel.shaper.eval_f0(self.channel.static_bias)
    }
}

#[derive(Debug, Clone)]
pub struct StereoTubeTriodeDsp {
    config: TriodeConfig,
    left: TriodeChannelCore,
    right: TriodeChannelCore,
    shared_sag: PowerSupplySagEngine,
}

impl StereoTubeTriodeDsp {
    pub fn new(config: TriodeConfig) -> Result<Self, TriodeDspError> {
        config.validate()?;
        let profile = config.model.profile();
        Ok(Self {
            left: TriodeChannelCore::new(&config),
            right: TriodeChannelCore::new(&config),
            shared_sag: PowerSupplySagEngine::new(&config, profile),
            config,
        })
    }

    pub fn set_config(&mut self, config: TriodeConfig) -> Result<(), TriodeDspError> {
        config.validate()?;
        let profile = config.model.profile();
        self.left.update_config(&config);
        self.right.update_config(&config);
        self.shared_sag.update(&config, profile);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &TriodeConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.shared_sag.reset();
    }

    pub fn process_frame_f64(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let l_dry = sanitize_sample_f64(left_in);
        let r_dry = sanitize_sample_f64(right_in);
        let ll = abs_f64(l_dry * self.left.drive_lin);
        let lr = abs_f64(r_dry * self.right.drive_lin);
        let rail = self
            .shared_sag
            .process_load(sqrt_approx_f64(0.5 * (ll * ll + lr * lr)));
        (
            self.left.process_with_rail(l_dry, rail),
            self.right.process_with_rail(r_dry, rail),
        )
    }

    pub fn process_frame_f32(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (l, r) = self.process_frame_f64(f64::from(left_in), f64::from(right_in));
        (l as f32, r as f32)
    }

    pub fn process_stereo_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TriodeDspError> {
        if left.len() != right.len() {
            return Err(TriodeDspError::StereoLengthMismatch);
        }
        let mut idx = 0_usize;
        while idx < left.len() {
            (left[idx], right[idx]) = self.process_frame_f64(left[idx], right[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TriodeDspError> {
        if left.len() != right.len() {
            return Err(TriodeDspError::StereoLengthMismatch);
        }
        let mut idx = 0_usize;
        while idx < left.len() {
            (left[idx], right[idx]) = self.process_frame_f32(left[idx], right[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> StereoTriodeTelemetry {
        let rail = self.shared_sag.rail_ratio;
        let sag_db = self.shared_sag.sag_db();
        StereoTriodeTelemetry {
            left: self.left.telemetry(rail, sag_db),
            right: self.right.telemetry(rail, sag_db),
            shared_rail_voltage_ratio: rail,
            shared_sag_db: sag_db,
        }
    }
}
