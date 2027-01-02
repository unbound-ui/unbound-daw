#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, LOG10_E};
use core::fmt;

const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_WIDTH_DB: f64 = 0.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MIN_RANGE_DB: f64 = 0.0;
const MAX_RANGE_DB: f64 = 96.0;
const MAX_ATTACK_MS: f64 = 500.0;
const MAX_RELEASE_MS: f64 = 5000.0;
const MAX_HOLD_MS: f64 = 1000.0;
const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const FLOOR_DB: f64 = -240.0;
const DEFAULT_RMS_WINDOW_MS: f64 = 10.0;
const MAX_EXP_ARG: f64 = 700.0;
const MIN_EXP_ARG: f64 = -700.0;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpanderError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidRangeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidMakeupDb,
    InvalidBufferLength,
    NonFiniteInput,
}

impl ExpanderError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidThresholdDb => "阈值分贝值必须为有限数值且位于 -96.0 到 0.0 之间",
            Self::InvalidRatio => "扩展比必须为有限数值且位于 1.0 到 20.0 之间",
            Self::InvalidKneeWidthDb => "软拐点宽度必须为有限数值且位于 0.0 到 24.0 之间",
            Self::InvalidRangeDb => "最大衰减范围必须为有限数值且位于 0.0 到 96.0 之间",
            Self::InvalidAttackMs => "启动时间必须为有限正数且不超过 500.0 毫秒",
            Self::InvalidReleaseMs => "释放时间必须为有限正数且不超过 5000.0 毫秒",
            Self::InvalidHoldMs => "保持时间必须为有限非负数且不超过 1000.0 毫秒",
            Self::InvalidMakeupDb => "补偿增益必须为有限数值且位于 -24.0 到 24.0 之间",
            Self::InvalidBufferLength => "输入与输出缓冲长度不一致",
            Self::NonFiniteInput => "检测到非有限输入采样值",
        }
    }
}

impl fmt::Display for ExpanderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ExpanderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectorMode {
    #[default]
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpanderConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub range_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub detector_mode: DetectorMode,
    pub makeup_db: f64,
    pub bypass: bool,
}

impl ExpanderConfig {
    pub fn default_for_rate(sample_rate_hz: f64) -> Result<Self, ExpanderError> {
        let cfg = Self {
            sample_rate_hz,
            threshold_db: -36.0,
            ratio: 2.0,
            knee_width_db: 6.0,
            range_db: 24.0,
            attack_ms: 5.0,
            release_ms: 120.0,
            hold_ms: 10.0,
            detector_mode: DetectorMode::Peak,
            makeup_db: 0.0,
            bypass: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ExpanderError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(ExpanderError::InvalidSampleRate);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(ExpanderError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(ExpanderError::InvalidRatio);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(ExpanderError::InvalidKneeWidthDb);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(ExpanderError::InvalidRangeDb);
        }
        if !self.attack_ms.is_finite() || self.attack_ms <= 0.0 || self.attack_ms > MAX_ATTACK_MS {
            return Err(ExpanderError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms <= 0.0
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(ExpanderError::InvalidReleaseMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > MAX_HOLD_MS {
            return Err(ExpanderError::InvalidHoldMs);
        }
        if !self.makeup_db.is_finite()
            || self.makeup_db < MIN_MAKEUP_DB
            || self.makeup_db > MAX_MAKEUP_DB
        {
            return Err(ExpanderError::InvalidMakeupDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpanderMetrics {
    pub peak_input_db: f64,
    pub peak_output_db: f64,
    pub max_gain_reduction_db: f64,
    pub final_env_db: f64,
    pub processed_frames: usize,
}

impl Default for ExpanderMetrics {
    fn default() -> Self {
        Self {
            peak_input_db: FLOOR_DB,
            peak_output_db: FLOOR_DB,
            max_gain_reduction_db: 0.0,
            final_env_db: FLOOR_DB,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LogEnvelopeDetector {
    env_db: f64,
    rms_power: f64,
    rms_coeff: f64,
    rise_coeff: f64,
    fall_coeff: f64,
    mode: DetectorMode,
}

impl LogEnvelopeDetector {
    pub fn new(
        sample_rate_hz: f64,
        attack_ms: f64,
        release_ms: f64,
        mode: DetectorMode,
    ) -> Result<Self, ExpanderError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(ExpanderError::InvalidSampleRate);
        }
        if !attack_ms.is_finite() || attack_ms <= 0.0 || attack_ms > MAX_ATTACK_MS {
            return Err(ExpanderError::InvalidAttackMs);
        }
        if !release_ms.is_finite() || release_ms <= 0.0 || release_ms > MAX_RELEASE_MS {
            return Err(ExpanderError::InvalidReleaseMs);
        }
        Ok(Self {
            env_db: FLOOR_DB,
            rms_power: 0.0,
            rms_coeff: time_coeff(DEFAULT_RMS_WINDOW_MS, sample_rate_hz),
            rise_coeff: time_coeff(attack_ms, sample_rate_hz),
            fall_coeff: time_coeff(release_ms, sample_rate_hz),
            mode,
        })
    }

    pub fn update_params(
        &mut self,
        sample_rate_hz: f64,
        attack_ms: f64,
        release_ms: f64,
        mode: DetectorMode,
    ) {
        self.rms_coeff = time_coeff(DEFAULT_RMS_WINDOW_MS, sample_rate_hz);
        self.rise_coeff = time_coeff(attack_ms, sample_rate_hz);
        self.fall_coeff = time_coeff(release_ms, sample_rate_hz);
        self.mode = mode;
    }

    pub fn reset(&mut self) {
        self.env_db = FLOOR_DB;
        self.rms_power = 0.0;
    }

    pub fn current_env_db(&self) -> f64 {
        self.env_db
    }

    pub fn detect_level_db(&mut self, abs_sample: f64) -> f64 {
        let clamped = if abs_sample.is_finite() && abs_sample > 0.0 {
            abs_sample
        } else {
            0.0
        };
        let instant_db = match self.mode {
            DetectorMode::Peak => linear_to_db(clamped),
            DetectorMode::Rms => {
                let sq = clamped * clamped;
                self.rms_power = self.rms_coeff * self.rms_power + (1.0 - self.rms_coeff) * sq;
                linear_to_db(sqrt_approx(self.rms_power))
            }
        };
        let coeff = if instant_db > self.env_db {
            self.rise_coeff
        } else {
            self.fall_coeff
        };
        self.env_db = coeff * self.env_db + (1.0 - coeff) * instant_db;
        if self.env_db < FLOOR_DB {
            self.env_db = FLOOR_DB;
        }
        self.env_db
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DownwardExpander {
    config: ExpanderConfig,
    detector: LogEnvelopeDetector,
    gr_db: f64,
    gr_attack_coeff: f64,
    gr_release_coeff: f64,
    makeup_linear: f64,
    hold_samples: usize,
    hold_remaining: usize,
}

impl DownwardExpander {
    pub fn new(config: ExpanderConfig) -> Result<Self, ExpanderError> {
        config.validate()?;
        let detector = LogEnvelopeDetector::new(
            config.sample_rate_hz,
            config.attack_ms,
            config.release_ms,
            config.detector_mode,
        )?;
        let hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        Ok(Self {
            detector,
            gr_db: 0.0,
            gr_attack_coeff: time_coeff(config.attack_ms, config.sample_rate_hz),
            gr_release_coeff: time_coeff(config.release_ms, config.sample_rate_hz),
            makeup_linear: db_to_linear(config.makeup_db),
            hold_samples,
            hold_remaining: hold_samples,
            config,
        })
    }

    pub fn update_config(&mut self, config: ExpanderConfig) -> Result<(), ExpanderError> {
        config.validate()?;
        self.config = config;
        self.detector.update_params(
            config.sample_rate_hz,
            config.attack_ms,
            config.release_ms,
            config.detector_mode,
        );
        self.gr_attack_coeff = time_coeff(config.attack_ms, config.sample_rate_hz);
        self.gr_release_coeff = time_coeff(config.release_ms, config.sample_rate_hz);
        self.makeup_linear = db_to_linear(config.makeup_db);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        if self.hold_remaining > self.hold_samples {
            self.hold_remaining = self.hold_samples;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.detector.reset();
        self.gr_db = 0.0;
        self.hold_remaining = self.hold_samples;
    }

    pub fn config(&self) -> &ExpanderConfig {
        &self.config
    }

    pub fn current_env_db(&self) -> f64 {
        self.detector.current_env_db()
    }

    pub fn current_gain_reduction_db(&self) -> f64 {
        self.gr_db
    }

    pub fn current_gain_linear(&self) -> f64 {
        if self.config.bypass {
            1.0
        } else {
            db_to_linear(-self.gr_db) * self.makeup_linear
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        self.process_sample_mono_sidechain(input, input)
    }

    pub fn process_sample_mono_sidechain(&mut self, main_in: f32, sidechain_in: f32) -> f32 {
        if self.config.bypass {
            return main_in;
        }
        let abs_sc = abs_f64(f64::from(sidechain_in));
        let gain = self.step_detector_and_gain(abs_sc);
        (f64::from(main_in) * gain) as f32
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        if self.config.bypass {
            return (left, right);
        }
        let l = f64::from(left);
        let r = f64::from(right);
        let linked = match self.config.detector_mode {
            DetectorMode::Peak => {
                let al = abs_f64(l);
                let ar = abs_f64(r);
                if al >= ar { al } else { ar }
            }
            DetectorMode::Rms => sqrt_approx(0.5 * (l * l + r * r)),
        };
        let gain = self.step_detector_and_gain(linked);
        ((l * gain) as f32, (r * gain) as f32)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ExpanderMetrics, ExpanderError> {
        if input.len() != output.len() {
            return Err(ExpanderError::InvalidBufferLength);
        }
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut max_gr = 0.0;
        let mut idx = 0;
        while idx < input.len() {
            let x = input[idx];
            if !x.is_finite() {
                return Err(ExpanderError::NonFiniteInput);
            }
            let ax = abs_f64(f64::from(x));
            if ax > peak_in {
                peak_in = ax;
            }
            let y = self.process_sample_mono(x);
            let ay = abs_f64(f64::from(y));
            if ay > peak_out {
                peak_out = ay;
            }
            if self.gr_db > max_gr {
                max_gr = self.gr_db;
            }
            output[idx] = y;
            idx += 1;
        }
        Ok(ExpanderMetrics {
            peak_input_db: linear_to_db(peak_in),
            peak_output_db: linear_to_db(peak_out),
            max_gain_reduction_db: max_gr,
            final_env_db: self.detector.current_env_db(),
            processed_frames: input.len(),
        })
    }

    pub fn process_block_stereo(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<ExpanderMetrics, ExpanderError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(ExpanderError::InvalidBufferLength);
        }
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut max_gr = 0.0;
        let mut idx = 0;
        while idx < len {
            let li = left_in[idx];
            let ri = right_in[idx];
            if !li.is_finite() || !ri.is_finite() {
                return Err(ExpanderError::NonFiniteInput);
            }
            let in_mag = max_f64(abs_f64(f64::from(li)), abs_f64(f64::from(ri)));
            if in_mag > peak_in {
                peak_in = in_mag;
            }
            let (lo, ro) = self.process_sample_stereo(li, ri);
            let out_mag = max_f64(abs_f64(f64::from(lo)), abs_f64(f64::from(ro)));
            if out_mag > peak_out {
                peak_out = out_mag;
            }
            if self.gr_db > max_gr {
                max_gr = self.gr_db;
            }
            left_out[idx] = lo;
            right_out[idx] = ro;
            idx += 1;
        }
        Ok(ExpanderMetrics {
            peak_input_db: linear_to_db(peak_in),
            peak_output_db: linear_to_db(peak_out),
            max_gain_reduction_db: max_gr,
            final_env_db: self.detector.current_env_db(),
            processed_frames: len,
        })
    }

    fn step_detector_and_gain(&mut self, abs_sample: f64) -> f64 {
        let env_db = self.detector.detect_level_db(abs_sample);
        let gain_change_db = compute_gain_change_db(
            env_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_width_db,
            self.config.range_db,
        );
        let target_gr_db = if gain_change_db < 0.0 {
            -gain_change_db
        } else {
            0.0
        };
        if target_gr_db <= self.gr_db {
            self.hold_remaining = self.hold_samples;
            self.gr_db =
                self.gr_attack_coeff * self.gr_db + (1.0 - self.gr_attack_coeff) * target_gr_db;
        } else if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
        } else {
            self.gr_db =
                self.gr_release_coeff * self.gr_db + (1.0 - self.gr_release_coeff) * target_gr_db;
        }
        if self.gr_db < 0.0 {
            self.gr_db = 0.0;
        } else if self.gr_db > self.config.range_db {
            self.gr_db = self.config.range_db;
        }
        db_to_linear(-self.gr_db) * self.makeup_linear
    }
}

pub fn compute_gain_change_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    range_db: f64,
) -> f64 {
    if !input_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || !knee_width_db.is_finite()
        || !range_db.is_finite()
    {
        return 0.0;
    }
    let eff_ratio = if ratio < 1.0 { 1.0 } else { ratio };
    let slope_delta = eff_ratio - 1.0;
    if slope_delta <= 0.0 {
        return 0.0;
    }
    let eff_range = if range_db < 0.0 { 0.0 } else { range_db };
    let diff = input_db - threshold_db;
    let raw_gain = if knee_width_db <= 0.0 {
        if diff >= 0.0 { 0.0 } else { slope_delta * diff }
    } else {
        let half_knee = 0.5 * knee_width_db;
        if diff >= half_knee {
            0.0
        } else if diff <= -half_knee {
            slope_delta * diff
        } else {
            let offset = diff - half_knee;
            -(slope_delta / (2.0 * knee_width_db)) * offset * offset
        }
    };
    if raw_gain < -eff_range {
        -eff_range
    } else if raw_gain > 0.0 {
        0.0
    } else {
        raw_gain
    }
}

pub fn compute_output_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_width_db: f64,
    range_db: f64,
) -> f64 {
    input_db + compute_gain_change_db(input_db, threshold_db, ratio, knee_width_db, range_db)
}

pub fn slope_at_db(input_db: f64, threshold_db: f64, ratio: f64, knee_width_db: f64) -> f64 {
    let eff_ratio = if ratio < 1.0 { 1.0 } else { ratio };
    let slope_delta = eff_ratio - 1.0;
    let diff = input_db - threshold_db;
    if knee_width_db <= 0.0 {
        if diff >= 0.0 { 1.0 } else { eff_ratio }
    } else {
        let half_knee = 0.5 * knee_width_db;
        if diff >= half_knee {
            1.0
        } else if diff <= -half_knee {
            eff_ratio
        } else {
            1.0 - (slope_delta / knee_width_db) * (diff - half_knee)
        }
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_LEVEL {
        FLOOR_DB
    } else {
        20.0 * log10_approx(linear)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        0.0
    } else if db <= FLOOR_DB {
        0.0
    } else {
        pow10_approx(db * 0.05)
    }
}

fn time_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = 0.001 * ms * sample_rate_hz;
    if !samples.is_finite() || samples <= 0.0 {
        0.0
    } else {
        let c = exp_approx(-1.0 / samples);
        if c < 0.0 {
            0.0
        } else if c > 0.999_999_9 {
            0.999_999_9
        } else {
            c
        }
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> usize {
    if !ms.is_finite() || !sample_rate_hz.is_finite() || ms <= 0.0 || sample_rate_hz <= 0.0 {
        0
    } else {
        let raw = 0.001 * ms * sample_rate_hz;
        let rounded = raw + 0.5;
        if rounded <= 0.0 {
            0
        } else if rounded >= (usize::MAX as f64) {
            usize::MAX
        } else {
            rounded as usize
        }
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let exp_unbiased = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_unbiased;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut sum = 0.0;
    let mut term = t;
    let mut denom = 1.0;
    let mut step = 0;
    while step < 12 {
        sum += term / denom;
        term *= t2;
        denom += 2.0;
        step += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn log10_approx(x: f64) -> f64 {
    ln_approx(x) * LOG10_E
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= MAX_EXP_ARG {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    if x <= MIN_EXP_ARG {
        return 0.0;
    }
    let scaled = x * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut poly = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        poly += term;
        n += 1;
    }
    let pow2_bits = (((k + 1023) as u64) & 0x7ff) << 52;
    poly * f64::from_bits(pow2_bits)
}

fn pow10_approx(x: f64) -> f64 {
    exp_approx(x * LN_10)
}

#[cfg(test)]
mod tests;
