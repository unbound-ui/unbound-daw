use serde::{Deserialize, Serialize};

use crate::smoother::flush_denormal;

pub const MAX_LOOKAHEAD_SAMPLES: usize = 2048;
pub const OVERSAMPLING_FACTOR: usize = 4;
pub const POLYPHASE_TAPS_PER_PHASE: usize = 12;
pub const DETECTOR_GROUP_DELAY: usize = 5;
pub const MIN_INTERNAL_LOOKAHEAD_SAMPLES: usize = POLYPHASE_TAPS_PER_PHASE * 4;
pub const MAX_ATTACK_SMOOTH_SAMPLES: usize = 64;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

pub const MIN_CEILING_DBTP: f64 = -24.0;
pub const MAX_CEILING_DBTP: f64 = -0.1;
pub const DEFAULT_CEILING_DBTP: f64 = -1.0;

pub const MIN_DRIVE_DB: f64 = -24.0;
pub const MAX_DRIVE_DB: f64 = 24.0;
pub const DEFAULT_DRIVE_DB: f64 = 0.0;

pub const MIN_LOOKAHEAD_MS: f64 = 0.0;
pub const MAX_LOOKAHEAD_MS: f64 = 20.0;
pub const DEFAULT_LOOKAHEAD_MS: f64 = 5.0;

pub const MIN_HOLD_MS: f64 = 0.0;
pub const MAX_HOLD_MS: f64 = 100.0;
pub const DEFAULT_HOLD_MS: f64 = 2.0;

pub const MIN_RELEASE_FAST_MS: f64 = 5.0;
pub const MAX_RELEASE_FAST_MS: f64 = 250.0;
pub const DEFAULT_RELEASE_FAST_MS: f64 = 35.0;

pub const MIN_RELEASE_SLOW_MS: f64 = 50.0;
pub const MAX_RELEASE_SLOW_MS: f64 = 2_000.0;
pub const DEFAULT_RELEASE_SLOW_MS: f64 = 300.0;

pub const SILENCE_DBTP: f64 = -144.0;
pub const SILENCE_LINEAR_FLOOR: f64 = 1e-12;
pub const CEILING_SAFETY_FACTOR: f64 = 0.9999;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TruePeakLimiterParams {
    pub ceiling_dbtp: f64,
    pub drive_db: f64,
    pub lookahead_ms: f64,
    pub hold_ms: f64,
    pub release_fast_ms: f64,
    pub release_slow_ms: f64,
    pub stereo_linked: bool,
}

impl Default for TruePeakLimiterParams {
    fn default() -> Self {
        Self {
            ceiling_dbtp: DEFAULT_CEILING_DBTP,
            drive_db: DEFAULT_DRIVE_DB,
            lookahead_ms: DEFAULT_LOOKAHEAD_MS,
            hold_ms: DEFAULT_HOLD_MS,
            release_fast_ms: DEFAULT_RELEASE_FAST_MS,
            release_slow_ms: DEFAULT_RELEASE_SLOW_MS,
            stereo_linked: true,
        }
    }
}

impl TruePeakLimiterParams {
    pub fn sanitized(self) -> Self {
        let ceiling_dbtp = sanitize_or(self.ceiling_dbtp, DEFAULT_CEILING_DBTP)
            .clamp(MIN_CEILING_DBTP, MAX_CEILING_DBTP);
        let drive_db =
            sanitize_or(self.drive_db, DEFAULT_DRIVE_DB).clamp(MIN_DRIVE_DB, MAX_DRIVE_DB);
        let lookahead_ms = sanitize_or(self.lookahead_ms, DEFAULT_LOOKAHEAD_MS)
            .clamp(MIN_LOOKAHEAD_MS, MAX_LOOKAHEAD_MS);
        let hold_ms = sanitize_or(self.hold_ms, DEFAULT_HOLD_MS).clamp(MIN_HOLD_MS, MAX_HOLD_MS);
        let release_fast_ms = sanitize_or(self.release_fast_ms, DEFAULT_RELEASE_FAST_MS)
            .clamp(MIN_RELEASE_FAST_MS, MAX_RELEASE_FAST_MS);
        let release_slow_ms = sanitize_or(self.release_slow_ms, DEFAULT_RELEASE_SLOW_MS)
            .clamp(MIN_RELEASE_SLOW_MS, MAX_RELEASE_SLOW_MS)
            .max(release_fast_ms);
        Self {
            ceiling_dbtp,
            drive_db,
            lookahead_ms,
            hold_ms,
            release_fast_ms,
            release_slow_ms,
            stereo_linked: self.stereo_linked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LimiterTelemetry {
    pub gain_reduction_db: f64,
    pub peak_gain_reduction_db: f64,
    pub input_true_peak_dbtp: f64,
    pub output_true_peak_dbtp: f64,
    pub limiter_active: bool,
    pub latency_samples: usize,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            input_true_peak_dbtp: SILENCE_DBTP,
            output_true_peak_dbtp: SILENCE_DBTP,
            limiter_active: false,
            latency_samples: 0,
        }
    }
}

#[inline]
pub fn sanitize_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
pub fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample)
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    sanitize_or(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub fn linear_to_dbtp(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_LINEAR_FLOOR {
        return SILENCE_DBTP;
    }
    (20.0 * linear.abs().log10()).max(SILENCE_DBTP)
}
