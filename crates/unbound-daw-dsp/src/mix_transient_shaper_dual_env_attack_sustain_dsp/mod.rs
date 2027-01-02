#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_10: f32 = 2.302_585_1;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const MIN_ENV_DENOM: f32 = 1.0e-5;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MAX_TOTAL_GAIN_DB: f32 = 30.0;
const MIN_FAST_ATTACK_MS: f32 = 0.05;
const MAX_FAST_ATTACK_MS: f32 = 50.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_ATTACK_MS: f32 = 2.0;
const MAX_SLOW_ATTACK_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 10.0;
const MAX_SLOW_RELEASE_MS: f32 = 2_000.0;
const MIN_SENSITIVITY: f32 = 0.1;
const MAX_SENSITIVITY: f32 = 4.0;
const GAIN_SMOOTH_MS: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidFastAttackTime,
    InvalidFastReleaseTime,
    InvalidSlowAttackTime,
    InvalidSlowReleaseTime,
    InvalidSensitivity,
    InvalidOutputGain,
    InvalidMix,
    MismatchedStereoLength,
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidAttackGain => "起音增益无效，必须为有限值且位于 -24 至 24 dB 之间",
            Self::InvalidSustainGain => "延音增益无效，必须为有限值且位于 -24 至 24 dB 之间",
            Self::InvalidFastAttackTime => {
                "快包络起音时间无效，必须为有限值且位于 0.05 至 50 ms 之间"
            }
            Self::InvalidFastReleaseTime => {
                "快包络释放时间无效，必须为有限值且位于 1 至 500 ms 之间"
            }
            Self::InvalidSlowAttackTime => {
                "慢包络起音时间无效，必须为有限值且位于 2 至 500 ms 之间"
            }
            Self::InvalidSlowReleaseTime => {
                "慢包络释放时间无效，必须为有限值且位于 10 至 2000 ms 之间"
            }
            Self::InvalidSensitivity => "灵敏度无效，必须为有限值且位于 0.1 至 4.0 之间",
            Self::InvalidOutputGain => "输出增益无效，必须为有限值且位于 -24 至 24 dB 之间",
            Self::InvalidMix => "干湿比无效，必须为有限值且位于 0.0 至 1.0 之间",
            Self::MismatchedStereoLength => "立体声左右声道缓冲区长度不一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub sensitivity: f32,
    pub output_gain_db: f32,
    pub mix: f32,
    pub soft_clip: bool,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            fast_attack_ms: 0.5,
            fast_release_ms: 15.0,
            slow_attack_ms: 25.0,
            slow_release_ms: 180.0,
            sensitivity: 1.0,
            output_gain_db: 0.0,
            mix: 1.0,
            soft_clip: true,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !is_in_range(self.attack_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !is_in_range(self.sustain_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !is_in_range(self.fast_attack_ms, MIN_FAST_ATTACK_MS, MAX_FAST_ATTACK_MS) {
            return Err(TransientShaperError::InvalidFastAttackTime);
        }
        if !is_in_range(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidFastReleaseTime);
        }
        if !is_in_range(self.slow_attack_ms, MIN_SLOW_ATTACK_MS, MAX_SLOW_ATTACK_MS) {
            return Err(TransientShaperError::InvalidSlowAttackTime);
        }
        if !is_in_range(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidSlowReleaseTime);
        }
        if !is_in_range(self.sensitivity, MIN_SENSITIVITY, MAX_SENSITIVITY) {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !is_in_range(self.output_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputGain);
        }
        if !is_in_range(self.mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperTelemetry {
    pub fast_env: f32,
    pub slow_env: f32,
    pub diff_env: f32,
    pub attack_activity: f32,
    pub sustain_activity: f32,
    pub applied_gain_db: f32,
    pub applied_gain_linear: f32,
    pub processed_samples: u64,
}

#[derive(Debug, Clone)]
pub struct TransientShaper {
    config: TransientShaperConfig,
    fast_att_c: f32,
    fast_rel_c: f32,
    slow_att_c: f32,
    slow_rel_c: f32,
    gain_smooth_c: f32,
    output_gain_lin: f32,
    fast_env: f32,
    slow_env: f32,
    diff_env: f32,
    attack_activity: f32,
    sustain_activity: f32,
    smoothed_gain_db: f32,
    applied_gain_lin: f32,
    processed_samples: u64,
}

impl TransientShaper {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let mut shaper = Self {
            config,
            fast_att_c: 0.0,
            fast_rel_c: 0.0,
            slow_att_c: 0.0,
            slow_rel_c: 0.0,
            gain_smooth_c: 0.0,
            output_gain_lin: 1.0,
            fast_env: 0.0,
            slow_env: 0.0,
            diff_env: 0.0,
            attack_activity: 0.0,
            sustain_activity: 0.0,
            smoothed_gain_db: 0.0,
            applied_gain_lin: 1.0,
            processed_samples: 0,
        };
        shaper.recompute_coefficients();
        Ok(shaper)
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.diff_env = 0.0;
        self.attack_activity = 0.0;
        self.sustain_activity = 0.0;
        self.smoothed_gain_db = 0.0;
        self.applied_gain_lin = 1.0;
        self.processed_samples = 0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let detector = abs_f32(dry);
        let gain_lin = self.advance_envelope(detector);
        let wet = self.apply_output_stage(dry * gain_lin);
        self.processed_samples = self.processed_samples.saturating_add(1);
        dry + (wet - dry) * self.config.mix
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let detector = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        let gain_lin = self.advance_envelope(detector);
        let wet_l = self.apply_output_stage(dry_l * gain_lin);
        let wet_r = self.apply_output_stage(dry_r * gain_lin);
        self.processed_samples = self.processed_samples.saturating_add(1);
        let mix = self.config.mix;
        (dry_l + (wet_l - dry_l) * mix, dry_r + (wet_r - dry_r) * mix)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::MismatchedStereoLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        TransientShaperTelemetry {
            fast_env: self.fast_env,
            slow_env: self.slow_env,
            diff_env: self.diff_env,
            attack_activity: self.attack_activity,
            sustain_activity: self.sustain_activity,
            applied_gain_db: self.smoothed_gain_db,
            applied_gain_linear: self.applied_gain_lin,
            processed_samples: self.processed_samples,
        }
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.fast_att_c = one_pole_coeff(self.config.fast_attack_ms, sr);
        self.fast_rel_c = one_pole_coeff(self.config.fast_release_ms, sr);
        self.slow_att_c = one_pole_coeff(self.config.slow_attack_ms, sr);
        self.slow_rel_c = one_pole_coeff(self.config.slow_release_ms, sr);
        self.gain_smooth_c = one_pole_coeff(GAIN_SMOOTH_MS, sr);
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
    }

    fn advance_envelope(&mut self, detector: f32) -> f32 {
        let fast_c = if detector > self.fast_env {
            self.fast_att_c
        } else {
            self.fast_rel_c
        };
        let slow_c = if detector > self.slow_env {
            self.slow_att_c
        } else {
            self.slow_rel_c
        };
        self.fast_env = fast_c * self.fast_env + (1.0 - fast_c) * detector;
        self.slow_env = slow_c * self.slow_env + (1.0 - slow_c) * detector;

        let diff = self.fast_env - self.slow_env;
        self.diff_env = diff;

        let denom = self.fast_env + self.slow_env + MIN_ENV_DENOM;
        let scaled = (diff / denom) * self.config.sensitivity;
        let shaped = tanh_f32(scaled * 2.0);

        let attack_act = if shaped > 0.0 {
            clamp_f32(shaped, 0.0, 1.0)
        } else {
            0.0
        };
        let sustain_act = if shaped < 0.0 {
            clamp_f32(-shaped, 0.0, 1.0)
        } else {
            0.0
        };

        self.attack_activity = attack_act;
        self.sustain_activity = sustain_act;

        let target_gain_db = clamp_f32(
            self.config.attack_gain_db * attack_act + self.config.sustain_gain_db * sustain_act,
            -MAX_TOTAL_GAIN_DB,
            MAX_TOTAL_GAIN_DB,
        );

        self.smoothed_gain_db = self.gain_smooth_c * self.smoothed_gain_db
            + (1.0 - self.gain_smooth_c) * target_gain_db;
        let gain_lin = db_to_linear(self.smoothed_gain_db);
        self.applied_gain_lin = gain_lin;
        gain_lin
    }

    fn apply_output_stage(&self, value: f32) -> f32 {
        let scaled = value * self.output_gain_lin;
        if self.config.soft_clip {
            soft_limit(scaled)
        } else {
            sanitize_sample(scaled)
        }
    }
}

fn is_in_range(value: f32, min_v: f32, max_v: f32) -> bool {
    value.is_finite() && value >= min_v && value <= max_v
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn clamp_f32(x: f32, min_v: f32, max_v: f32) -> f32 {
    if x < min_v {
        min_v
    } else if x > max_v {
        max_v
    } else {
        x
    }
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0e-6 {
        return 0.0;
    }
    clamp_f32(exp_f32(-1.0 / samples), 0.0, 0.999_999)
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (LN_10 * 0.05))
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 80.0);
    let scaled = clamped * INV_LN_2;
    let k = floor_f32(scaled + 0.5);
    let r = clamped - k * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    ldexp_f32(poly, k as i32)
}

fn floor_f32(x: f32) -> f32 {
    let t = x as i32;
    let tf = t as f32;
    if tf > x { tf - 1.0 } else { tf }
}

fn ldexp_f32(value: f32, exp: i32) -> f32 {
    let mut out = value;
    let mut remaining = exp;
    while remaining > 0 {
        out *= 2.0;
        remaining -= 1;
    }
    while remaining < 0 {
        out *= 0.5;
        remaining += 1;
    }
    out
}

fn tanh_f32(x: f32) -> f32 {
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2x = exp_f32(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn soft_limit(x: f32) -> f32 {
    let abs_x = abs_f32(x);
    if abs_x <= 0.9 {
        return x;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let excess = abs_x - 0.9;
    sign * (0.9 + 0.1 * tanh_f32(excess * 10.0))
}

#[cfg(test)]
mod tests;
