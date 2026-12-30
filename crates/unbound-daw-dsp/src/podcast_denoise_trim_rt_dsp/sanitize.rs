pub const PODCAST_RT_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const PODCAST_RT_EPSILON_LINEAR: f32 = 1.0e-6;
pub const PODCAST_RT_MIN_DB: f32 = -120.0;
pub const PODCAST_RT_MAX_DB: f32 = 24.0;
pub const PODCAST_RT_DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

#[inline]
pub fn sanitize_podcast_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < PODCAST_RT_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < PODCAST_RT_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    if !sample_rate_hz.is_finite() || sample_rate_hz < 8_000.0 {
        return PODCAST_RT_DEFAULT_SAMPLE_RATE_HZ;
    }
    sample_rate_hz.clamp(8_000.0, 384_000.0)
}

#[inline]
pub fn db_to_linear_safe(db: f32) -> f32 {
    if !db.is_finite() || db <= PODCAST_RT_MIN_DB {
        return 0.0;
    }
    let clamped = db.clamp(PODCAST_RT_MIN_DB, PODCAST_RT_MAX_DB);
    let linear = 10.0_f32.powf(clamped * 0.05);
    if linear.is_finite() && linear >= PODCAST_RT_DENORMAL_FLOOR {
        linear
    } else {
        0.0
    }
}

#[inline]
pub fn linear_to_db_safe(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= PODCAST_RT_EPSILON_LINEAR {
        return PODCAST_RT_MIN_DB;
    }
    (20.0 * linear.log10()).clamp(PODCAST_RT_MIN_DB, PODCAST_RT_MAX_DB)
}

#[inline]
pub fn coeff_from_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    let sr = sanitize_sample_rate(sample_rate_hz);
    let safe_ms = if ms.is_finite() && ms > 0.0 {
        ms.clamp(0.05, 5_000.0)
    } else {
        1.0
    };
    let tau_samples = (safe_ms * 0.001) * sr;
    let coeff = 1.0 - (-1.0 / tau_samples.max(1.0)).exp();
    if coeff.is_finite() {
        coeff.clamp(1.0e-5, 1.0)
    } else {
        0.1
    }
}
