pub const LOOPER_DENORMAL_EPS: f32 = 1.0e-20;

#[inline]
pub fn sanitize_sample(sample: f32, sanitized_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < LOOPER_DENORMAL_EPS {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_gain(gain: f32, fallback: f32) -> f32 {
    if !gain.is_finite() || gain.abs() < LOOPER_DENORMAL_EPS {
        return fallback;
    }
    gain
}

#[inline]
pub fn clamp_safety_ceiling(sample: f32, ceiling: f32) -> f32 {
    let limit = if ceiling.is_finite() && ceiling >= 0.0 {
        ceiling
    } else {
        1.0
    };
    sample.clamp(-limit, limit)
}
