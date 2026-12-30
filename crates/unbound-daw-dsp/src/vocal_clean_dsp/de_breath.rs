use crate::smoother::flush_denormal;
use std::f64::consts::PI;

pub const DEFAULT_DE_BREATH_RAMP_MS: f32 = 8.0;
pub const DEFAULT_BREATH_GAIN_DB: f32 = -12.0;
pub const MIN_SEGMENT_GAIN_DB: f32 = -48.0;
pub const MAX_SEGMENT_GAIN_DB: f32 = 6.0;

#[inline]
pub fn clamp_segment_gain_db(gain_db: f32) -> f32 {
    if gain_db.is_finite() {
        gain_db.clamp(MIN_SEGMENT_GAIN_DB, MAX_SEGMENT_GAIN_DB)
    } else {
        0.0
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if db.is_finite() {
        10.0_f32.powf(db * 0.05)
    } else {
        1.0
    }
}

#[inline]
pub fn linear_to_dbfs(linear: f32) -> f32 {
    let mag = if linear.is_finite() {
        linear.abs()
    } else {
        0.0
    };
    if mag <= 1e-12 {
        -240.0
    } else {
        20.0 * mag.log10()
    }
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        flush_denormal(f64::from(sample)) as f32
    } else {
        0.0
    }
}

#[inline]
pub fn raised_cosine_ramp(u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    0.5 * (1.0 - (PI * clamped).cos())
}

#[inline]
pub fn evaluate_segment_ramp_gain(
    frame: u64,
    start_frame: u64,
    end_frame: u64,
    target_gain: f32,
    ramp_frames: u64,
) -> f64 {
    if frame < start_frame || frame >= end_frame || end_frame <= start_frame {
        return 1.0;
    }
    let safe_target = if target_gain.is_finite() {
        f64::from(target_gain.clamp(0.0, 4.0))
    } else {
        1.0
    };
    let seg_len = end_frame - start_frame;
    let effective_ramp = ramp_frames.min(seg_len / 2);
    if effective_ramp == 0 {
        return safe_target;
    }
    let offset = frame - start_frame;
    let dist_from_end = end_frame - frame;
    let weight = if offset < effective_ramp {
        raised_cosine_ramp((offset as f64) / (effective_ramp as f64))
    } else if dist_from_end <= effective_ramp {
        raised_cosine_ramp(((dist_from_end - 1) as f64) / (effective_ramp as f64))
    } else {
        1.0
    };
    1.0 + (safe_target - 1.0) * weight
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeBreathConfig {
    pub ramp_ms: f32,
    pub default_gain_db: f32,
}

impl Default for DeBreathConfig {
    fn default() -> Self {
        Self {
            ramp_ms: DEFAULT_DE_BREATH_RAMP_MS,
            default_gain_db: DEFAULT_BREATH_GAIN_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeBreathKernel {
    sample_rate: u32,
    ramp_frames: u64,
}

impl Default for DeBreathKernel {
    fn default() -> Self {
        Self::new(48_000, DEFAULT_DE_BREATH_RAMP_MS)
    }
}

impl DeBreathKernel {
    pub fn new(sample_rate: u32, ramp_ms: f32) -> Self {
        let sr = sample_rate.max(1);
        let safe_ms = if ramp_ms.is_finite() {
            ramp_ms.clamp(0.5, 50.0)
        } else {
            DEFAULT_DE_BREATH_RAMP_MS
        };
        let ramp_frames = ((f64::from(sr) * f64::from(safe_ms) * 0.001).round() as u64).max(1);
        Self {
            sample_rate: sr,
            ramp_frames,
        }
    }

    pub fn prepare(&mut self, sample_rate: u32, ramp_ms: f32) {
        *self = Self::new(sample_rate, ramp_ms);
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn ramp_frames(&self) -> u64 {
        self.ramp_frames
    }

    #[inline]
    pub fn gain_at_frame(
        &self,
        frame: u64,
        start_frame: u64,
        end_frame: u64,
        target_gain_linear: f32,
    ) -> f64 {
        evaluate_segment_ramp_gain(
            frame,
            start_frame,
            end_frame,
            target_gain_linear,
            self.ramp_frames,
        )
    }
}
