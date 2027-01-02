#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_RATE_PER_SEC: f64 = 1.0e-6;
const MAX_RATE_PER_SEC: f64 = 1.0e9;
const MIN_OUTPUT_ABS: f64 = 1.0e-3;
const MAX_OUTPUT_ABS_LIMIT: f64 = 1.0e6;
const EPSILON_STEP: f64 = 1.0e-15;
const SQRT_NEWTON_STEPS: usize = 16;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 {
        -x
    } else if x == 0.0 {
        0.0
    } else {
        x
    }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sqrt_non_negative(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x } else { 1.0 };
    let mut i = 0;
    while i < SQRT_NEWTON_STEPS {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, abs_f64(next)) {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewLimitMode {
    Hard,
    SoftKnee,
    SoftRational,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewSlopeMode {
    BipolarDelta,
    MagnitudeEnvelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Independent,
    LinkedMax,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SlewError {
    InvalidSampleRate(f64),
    InvalidRiseRate(f64),
    InvalidFallRate(f64),
    InvalidKneeRatio(f64),
    InvalidMix(f64),
    InvalidMaxOutputAbs(f64),
}

impl SlewError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate(_) => "采样率必须是有限数值且位于 1000 Hz 至 768000 Hz 之间",
            Self::InvalidRiseRate(_) => "上升斜率上限必须是有限数值且位于 1e-6 至 1e9 之间",
            Self::InvalidFallRate(_) => "下降斜率上限必须是有限数值且位于 1e-6 至 1e9 之间",
            Self::InvalidKneeRatio(_) => "软拐点比例必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMix(_) => "干湿比必须是有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMaxOutputAbs(_) => "输出幅值上限必须是有限数值且位于 1e-3 至 1e6 之间",
        }
    }
}

impl fmt::Display for SlewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewConfig {
    pub sample_rate_hz: f64,
    pub rise_rate_per_sec: f64,
    pub fall_rate_per_sec: f64,
    pub limit_mode: SlewLimitMode,
    pub slope_mode: SlewSlopeMode,
    pub stereo_link: StereoLinkMode,
    pub knee_ratio: f64,
    pub mix: f64,
    pub max_output_abs: f64,
}

impl Default for SlewConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rise_rate_per_sec: 12_000.0,
            fall_rate_per_sec: 4_000.0,
            limit_mode: SlewLimitMode::Hard,
            slope_mode: SlewSlopeMode::BipolarDelta,
            stereo_link: StereoLinkMode::LinkedMax,
            knee_ratio: 0.25,
            mix: 1.0,
            max_output_abs: 16.0,
        }
    }
}

impl SlewConfig {
    pub fn new(
        sample_rate_hz: f64,
        rise_rate_per_sec: f64,
        fall_rate_per_sec: f64,
    ) -> Result<Self, SlewError> {
        let cfg = Self {
            sample_rate_hz,
            rise_rate_per_sec,
            fall_rate_per_sec,
            ..Self::default()
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), SlewError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SlewError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.rise_rate_per_sec.is_finite()
            || self.rise_rate_per_sec < MIN_RATE_PER_SEC
            || self.rise_rate_per_sec > MAX_RATE_PER_SEC
        {
            return Err(SlewError::InvalidRiseRate(self.rise_rate_per_sec));
        }
        if !self.fall_rate_per_sec.is_finite()
            || self.fall_rate_per_sec < MIN_RATE_PER_SEC
            || self.fall_rate_per_sec > MAX_RATE_PER_SEC
        {
            return Err(SlewError::InvalidFallRate(self.fall_rate_per_sec));
        }
        if !self.knee_ratio.is_finite() || self.knee_ratio < 0.0 || self.knee_ratio > 1.0 {
            return Err(SlewError::InvalidKneeRatio(self.knee_ratio));
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SlewError::InvalidMix(self.mix));
        }
        if !self.max_output_abs.is_finite()
            || self.max_output_abs < MIN_OUTPUT_ABS
            || self.max_output_abs > MAX_OUTPUT_ABS_LIMIT
        {
            return Err(SlewError::InvalidMaxOutputAbs(self.max_output_abs));
        }
        Ok(())
    }

    pub fn max_rise_step(&self) -> f64 {
        self.rise_rate_per_sec / self.sample_rate_hz
    }

    pub fn max_fall_step(&self) -> f64 {
        self.fall_rate_per_sec / self.sample_rate_hz
    }

    pub fn asymmetry_ratio(&self) -> f64 {
        self.rise_rate_per_sec / self.fall_rate_per_sec
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlewTelemetry {
    pub processed_frames: u64,
    pub rise_limited_count: u64,
    pub fall_limited_count: u64,
    pub non_finite_sanitized_count: u64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub peak_rise_rate_per_sec: f64,
    pub peak_fall_rate_per_sec: f64,
    pub max_slew_reduction: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewSampleResult {
    pub output: f64,
    pub raw_delta: f64,
    pub applied_delta: f64,
    pub scale: f64,
    pub is_rise: bool,
    pub limited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlopeStepLimits {
    pub rise_step: f64,
    pub fall_step: f64,
}

pub fn compute_effective_slope_limits(config: &SlewConfig) -> Result<SlopeStepLimits, SlewError> {
    config.validate()?;
    Ok(SlopeStepLimits {
        rise_step: config.max_rise_step(),
        fall_step: config.max_fall_step(),
    })
}

pub fn apply_soft_knee_limit(magnitude: f64, limit: f64, knee_ratio: f64) -> f64 {
    let mag = max_f64(0.0, magnitude);
    let lim = max_f64(EPSILON_STEP, limit);
    let k = clamp_f64(knee_ratio, 0.0, 1.0);
    if k <= EPSILON_STEP {
        return min_f64(mag, lim);
    }
    let knee_start = lim * (1.0 - k);
    if mag <= knee_start {
        return mag;
    }
    let span = max_f64(EPSILON_STEP, lim - knee_start);
    let excess = mag - knee_start;
    let shaped = excess / (1.0 + excess / span);
    min_f64(lim, knee_start + shaped)
}

pub fn apply_soft_rational_limit(magnitude: f64, limit: f64) -> f64 {
    let mag = max_f64(0.0, magnitude);
    let lim = max_f64(EPSILON_STEP, limit);
    let u = mag / lim;
    lim * (u / sqrt_non_negative(1.0 + u * u))
}

fn evaluate_limited_magnitude(
    raw_mag: f64,
    limit: f64,
    mode: SlewLimitMode,
    knee_ratio: f64,
) -> (f64, bool) {
    match mode {
        SlewLimitMode::Hard => {
            if raw_mag > limit {
                (limit, true)
            } else {
                (raw_mag, false)
            }
        }
        SlewLimitMode::SoftKnee => {
            let out = apply_soft_knee_limit(raw_mag, limit, knee_ratio);
            (out, raw_mag - out > EPSILON_STEP)
        }
        SlewLimitMode::SoftRational => {
            let out = apply_soft_rational_limit(raw_mag, limit);
            (out, raw_mag - out > EPSILON_STEP)
        }
    }
}

fn choose_is_rise(input: f64, prev: f64, slope_mode: SlewSlopeMode) -> bool {
    match slope_mode {
        SlewSlopeMode::BipolarDelta => input >= prev,
        SlewSlopeMode::MagnitudeEnvelope => abs_f64(input) > abs_f64(prev),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsymmetricSlewLimiter {
    config: SlewConfig,
    prev_output: f64,
    telemetry: SlewTelemetry,
}

impl AsymmetricSlewLimiter {
    pub fn new(
        sample_rate_hz: f64,
        rise_rate_per_sec: f64,
        fall_rate_per_sec: f64,
    ) -> Result<Self, SlewError> {
        let config = SlewConfig::new(sample_rate_hz, rise_rate_per_sec, fall_rate_per_sec)?;
        Ok(Self {
            config,
            prev_output: 0.0,
            telemetry: SlewTelemetry::default(),
        })
    }

    pub fn from_config(config: SlewConfig) -> Result<Self, SlewError> {
        config.validate()?;
        Ok(Self {
            config,
            prev_output: 0.0,
            telemetry: SlewTelemetry::default(),
        })
    }

    pub fn config(&self) -> SlewConfig {
        self.config
    }

    pub fn set_config(&mut self, config: SlewConfig) -> Result<(), SlewError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self, initial_value: f64) {
        let safe = if initial_value.is_finite() {
            clamp_f64(
                initial_value,
                -self.config.max_output_abs,
                self.config.max_output_abs,
            )
        } else {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
            0.0
        };
        self.prev_output = safe;
    }

    pub fn last_output(&self) -> f64 {
        self.prev_output
    }

    pub fn telemetry(&self) -> SlewTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = SlewTelemetry::default();
    }

    pub fn max_rise_step(&self) -> f64 {
        self.config.max_rise_step()
    }

    pub fn max_fall_step(&self) -> f64 {
        self.config.max_fall_step()
    }

    pub fn estimate_rise_time_ms(&self, delta: f64) -> f64 {
        let mag = abs_f64(delta);
        if mag <= EPSILON_STEP {
            return 0.0;
        }
        (mag / self.config.rise_rate_per_sec) * 1_000.0
    }

    pub fn estimate_fall_time_ms(&self, delta: f64) -> f64 {
        let mag = abs_f64(delta);
        if mag <= EPSILON_STEP {
            return 0.0;
        }
        (mag / self.config.fall_rate_per_sec) * 1_000.0
    }

    fn plan_delta(&mut self, sample: f64) -> (f64, f64, f64, f64, bool, bool) {
        let safe_in = if sample.is_finite() {
            sample
        } else {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
            0.0
        };
        let raw_delta = safe_in - self.prev_output;
        let is_rise = choose_is_rise(safe_in, self.prev_output, self.config.slope_mode);
        let raw_mag = abs_f64(raw_delta);
        let limit_step = if is_rise {
            self.config.max_rise_step()
        } else {
            self.config.max_fall_step()
        };
        let (limited_mag, limited) = evaluate_limited_magnitude(
            raw_mag,
            limit_step,
            self.config.limit_mode,
            self.config.knee_ratio,
        );
        let scale = if raw_mag > EPSILON_STEP {
            clamp_f64(limited_mag / raw_mag, 0.0, 1.0)
        } else {
            1.0
        };
        (safe_in, raw_delta, limited_mag, scale, is_rise, limited)
    }

    fn commit_step(
        &mut self,
        safe_in: f64,
        raw_delta: f64,
        scale: f64,
        is_rise: bool,
        limited: bool,
    ) -> SlewSampleResult {
        let applied_delta = raw_delta * scale;
        let wet = self.prev_output + applied_delta;
        let blended = safe_in + (wet - safe_in) * self.config.mix;
        let bounded = clamp_f64(
            blended,
            -self.config.max_output_abs,
            self.config.max_output_abs,
        );
        let actual_delta = bounded - self.prev_output;
        self.prev_output = bounded;

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if limited {
            if is_rise {
                self.telemetry.rise_limited_count =
                    self.telemetry.rise_limited_count.saturating_add(1);
            } else {
                self.telemetry.fall_limited_count =
                    self.telemetry.fall_limited_count.saturating_add(1);
            }
        }
        let in_abs = abs_f64(safe_in);
        let out_abs = abs_f64(bounded);
        if in_abs > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_abs;
        }
        if out_abs > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_abs;
        }
        let rate = actual_delta * self.config.sample_rate_hz;
        if rate > self.telemetry.peak_rise_rate_per_sec {
            self.telemetry.peak_rise_rate_per_sec = rate;
        }
        if -rate > self.telemetry.peak_fall_rate_per_sec {
            self.telemetry.peak_fall_rate_per_sec = -rate;
        }
        let reduction = max_f64(0.0, abs_f64(raw_delta) - abs_f64(applied_delta));
        if reduction > self.telemetry.max_slew_reduction {
            self.telemetry.max_slew_reduction = reduction;
        }

        SlewSampleResult {
            output: bounded,
            raw_delta,
            applied_delta,
            scale,
            is_rise,
            limited,
        }
    }

    pub fn process_sample_detailed(&mut self, sample: f64) -> SlewSampleResult {
        let (safe_in, raw_delta, _limited_mag, scale, is_rise, limited) = self.plan_delta(sample);
        self.commit_step(safe_in, raw_delta, scale, is_rise, limited)
    }

    pub fn process_sample(&mut self, sample: f64) -> f64 {
        self.process_sample_detailed(sample).output
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSlewLimiter {
    left: AsymmetricSlewLimiter,
    right: AsymmetricSlewLimiter,
}

impl StereoSlewLimiter {
    pub fn from_config(config: SlewConfig) -> Result<Self, SlewError> {
        let left = AsymmetricSlewLimiter::from_config(config)?;
        let right = AsymmetricSlewLimiter::from_config(config)?;
        Ok(Self { left, right })
    }

    pub fn config(&self) -> SlewConfig {
        self.left.config()
    }

    pub fn set_config(&mut self, config: SlewConfig) -> Result<(), SlewError> {
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self, initial_left: f64, initial_right: f64) {
        self.left.reset(initial_left);
        self.right.reset(initial_right);
    }

    pub fn left_telemetry(&self) -> SlewTelemetry {
        self.left.telemetry()
    }

    pub fn right_telemetry(&self) -> SlewTelemetry {
        self.right.telemetry()
    }

    pub fn reset_telemetry(&mut self) {
        self.left.reset_telemetry();
        self.right.reset_telemetry();
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let (sl, rl, _ml, scale_l, is_rise_l, lim_l) = self.left.plan_delta(left_in);
        let (sr, rr, _mr, scale_r, is_rise_r, lim_r) = self.right.plan_delta(right_in);
        let (eff_l, eff_r, eff_lim_l, eff_lim_r) = match self.left.config.stereo_link {
            StereoLinkMode::Independent => (scale_l, scale_r, lim_l, lim_r),
            StereoLinkMode::LinkedMax => {
                let shared = min_f64(scale_l, scale_r);
                let any_lim = lim_l || lim_r;
                (shared, shared, any_lim, any_lim)
            }
        };
        let out_l = self
            .left
            .commit_step(sl, rl, eff_l, is_rise_l, eff_lim_l)
            .output;
        let out_r = self
            .right
            .commit_step(sr, rr, eff_r, is_rise_r, eff_lim_r)
            .output;
        (out_l, out_r)
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f64]) {
        let mut idx = 0;
        while idx + 1 < interleaved.len() {
            let (out_l, out_r) = self.process_frame(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
    }

    pub fn process_planar(&mut self, left: &mut [f64], right: &mut [f64]) {
        let count = if left.len() <= right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut idx = 0;
        while idx < count {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
    }
}

#[cfg(test)]
mod tests;
