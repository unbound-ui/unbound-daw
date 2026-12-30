use std::f32::consts::FRAC_PI_2;

use super::types::{
    DEFAULT_LIMITER_CEILING_DBFS, DEFAULT_LUFS, MAX_LIMITER_CEILING_DBFS, MAX_LOUDNESS_TRIM_DB,
    MAX_TOTAL_GAIN_DB, MIN_LIMITER_CEILING_DBFS, MIN_LOUDNESS_TRIM_DB, MIN_TOTAL_GAIN_DB,
    SyncAuditionParams, sanitize_f32, sanitize_fade_ms, sanitize_sample, sanitize_sample_rate,
};

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    let safe_db = sanitize_f32(db, 0.0).clamp(-120.0, 36.0);
    sanitize_sample(10.0_f32.powf(safe_db * 0.05))
}

#[inline]
pub fn compute_loudness_gain_linear(params: &SyncAuditionParams) -> f32 {
    let trim_db =
        sanitize_f32(params.gain_trim_db, 0.0).clamp(MIN_LOUDNESS_TRIM_DB, MAX_LOUDNESS_TRIM_DB);
    let match_db = if params.loudness_match_enabled {
        let src = sanitize_f32(params.source_lufs, DEFAULT_LUFS);
        let dst = sanitize_f32(params.target_lufs, DEFAULT_LUFS);
        (dst - src).clamp(MIN_LOUDNESS_TRIM_DB, MAX_LOUDNESS_TRIM_DB)
    } else {
        0.0
    };
    let total_db = (trim_db + match_db).clamp(MIN_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
    db_to_linear(total_db)
}

#[inline]
pub fn equal_power_fade_in(progress: f32) -> f32 {
    let t = sanitize_f32(progress, 0.0).clamp(0.0, 1.0);
    sanitize_sample((t * FRAC_PI_2).sin())
}

#[inline]
pub fn equal_power_fade_out(progress: f32) -> f32 {
    let t = sanitize_f32(progress, 0.0).clamp(0.0, 1.0);
    sanitize_sample((t * FRAC_PI_2).cos())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampDirection {
    Idle,
    FadeIn,
    FadeOut,
}

#[derive(Debug, Clone, Copy)]
pub struct EqualPowerRamp {
    direction: RampDirection,
    step_index: usize,
    total_steps: usize,
    start_gain: f32,
    current_gain: f32,
}

impl EqualPowerRamp {
    pub const fn new_silent() -> Self {
        Self {
            direction: RampDirection::Idle,
            step_index: 0,
            total_steps: 1,
            start_gain: 0.0,
            current_gain: 0.0,
        }
    }

    pub fn fade_steps_for_ms(fade_ms: f32, sample_rate_hz: f32) -> usize {
        let ms = sanitize_fade_ms(fade_ms);
        let sr = sanitize_sample_rate(sample_rate_hz);
        ((ms * 0.001 * sr).round() as usize).max(1)
    }

    pub fn start_fade_in(&mut self, fade_ms: f32, sample_rate_hz: f32) {
        self.direction = RampDirection::FadeIn;
        self.step_index = 0;
        self.total_steps = Self::fade_steps_for_ms(fade_ms, sample_rate_hz);
        self.start_gain = 0.0;
        self.current_gain = 0.0;
    }

    pub fn start_fade_out_from_current(&mut self, fade_ms: f32, sample_rate_hz: f32) {
        let start = sanitize_sample(self.current_gain).clamp(0.0, 1.0);
        self.direction = RampDirection::FadeOut;
        self.step_index = 0;
        self.total_steps = Self::fade_steps_for_ms(fade_ms, sample_rate_hz);
        self.start_gain = start;
        self.current_gain = start;
    }

    pub fn reset_silent(&mut self) {
        self.direction = RampDirection::Idle;
        self.step_index = 0;
        self.total_steps = 1;
        self.start_gain = 0.0;
        self.current_gain = 0.0;
    }

    #[inline]
    pub const fn current_gain(&self) -> f32 {
        self.current_gain
    }

    #[inline]
    pub const fn is_fade_out_complete(&self) -> bool {
        matches!(self.direction, RampDirection::Idle) && self.current_gain == 0.0
    }

    #[inline]
    pub fn next_gain(&mut self) -> f32 {
        match self.direction {
            RampDirection::Idle => self.current_gain,
            RampDirection::FadeIn => {
                self.step_index += 1;
                if self.step_index >= self.total_steps {
                    self.direction = RampDirection::Idle;
                    self.current_gain = 1.0;
                } else {
                    let t = (self.step_index as f32) / (self.total_steps as f32);
                    self.current_gain = equal_power_fade_in(t);
                }
                self.current_gain
            }
            RampDirection::FadeOut => {
                self.step_index += 1;
                if self.step_index >= self.total_steps {
                    self.direction = RampDirection::Idle;
                    self.current_gain = 0.0;
                } else {
                    let t = (self.step_index as f32) / (self.total_steps as f32);
                    self.current_gain = sanitize_sample(self.start_gain * equal_power_fade_out(t));
                }
                self.current_gain
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GainSmoother {
    current: f32,
    target: f32,
    alpha: f32,
}

impl GainSmoother {
    pub fn new(initial: f32, tau_ms: f32, sample_rate_hz: f32) -> Self {
        let safe_init = sanitize_f32(initial, 1.0).max(0.0);
        let sr = sanitize_sample_rate(sample_rate_hz);
        let samples = (sanitize_f32(tau_ms, 5.0).max(0.1) * 0.001 * sr).max(1.0);
        let alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-5, 1.0);
        Self {
            current: safe_init,
            target: safe_init,
            alpha,
        }
    }

    pub fn set_immediate(&mut self, value: f32) {
        let safe = sanitize_f32(value, 1.0).max(0.0);
        self.current = safe;
        self.target = safe;
    }

    pub fn set_target(&mut self, value: f32) {
        let safe = sanitize_f32(value, 1.0).max(0.0);
        self.target = safe;
    }

    #[inline]
    pub const fn current(&self) -> f32 {
        self.current
    }

    #[inline]
    pub fn next_value(&mut self) -> f32 {
        self.current = sanitize_sample(self.current + (self.target - self.current) * self.alpha);
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SoftPeakLimiter {
    ceiling_linear: f32,
    release_coeff: f32,
    envelope: f32,
}

impl SoftPeakLimiter {
    pub fn new(sample_rate_hz: f32, ceiling_dbfs: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let clamped_db = sanitize_f32(ceiling_dbfs, DEFAULT_LIMITER_CEILING_DBFS)
            .clamp(MIN_LIMITER_CEILING_DBFS, MAX_LIMITER_CEILING_DBFS);
        let ceiling_linear = db_to_linear(clamped_db).clamp(0.05, 1.0);
        let release_samples = (0.040 * sr).max(1.0);
        let release_coeff = (-1.0 / release_samples).exp();
        Self {
            ceiling_linear,
            release_coeff,
            envelope: 0.0,
        }
    }

    pub fn set_ceiling_dbfs(&mut self, ceiling_dbfs: f32) {
        let clamped_db = sanitize_f32(ceiling_dbfs, DEFAULT_LIMITER_CEILING_DBFS)
            .clamp(MIN_LIMITER_CEILING_DBFS, MAX_LIMITER_CEILING_DBFS);
        self.ceiling_linear = db_to_linear(clamped_db).clamp(0.05, 1.0);
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }

    #[inline]
    pub const fn ceiling_linear(&self) -> f32 {
        self.ceiling_linear
    }

    #[inline]
    fn soft_guard(sample: f32, ceiling: f32) -> f32 {
        let clean = sanitize_sample(sample);
        let abs = clean.abs();
        let knee = ceiling * 0.92;
        if abs <= knee {
            clean
        } else {
            let headroom = (ceiling - knee).max(1e-6);
            let excess = (abs - knee) / headroom;
            let shaped = knee + headroom * excess.tanh();
            sanitize_sample(clean.signum() * shaped.min(ceiling))
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample(left);
        let clean_r = sanitize_sample(right);
        let peak = clean_l.abs().max(clean_r.abs());
        if peak > self.envelope {
            self.envelope = peak;
        } else {
            self.envelope = sanitize_sample(peak + (self.envelope - peak) * self.release_coeff);
        }
        let gain = if self.envelope > self.ceiling_linear {
            (self.ceiling_linear / self.envelope).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (
            Self::soft_guard(clean_l * gain, self.ceiling_linear),
            Self::soft_guard(clean_r * gain, self.ceiling_linear),
        )
    }
}
