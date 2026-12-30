use crate::smoother::flush_denormal;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_denormal(value as f64) as f32
}

#[inline]
pub fn sanitize_f32_counted(value: f32, non_finite_count: &mut u64) -> f32 {
    if !value.is_finite() {
        *non_finite_count = non_finite_count.saturating_add(1);
        return 0.0;
    }
    flush_denormal(value as f64) as f32
}

#[inline]
pub fn soft_limit_f32(
    value: f32,
    threshold: f32,
    drive: f32,
    enabled: bool,
    clipped_count: &mut u64,
    non_finite_count: &mut u64,
) -> f32 {
    let safe = sanitize_f32_counted(value, non_finite_count);
    if !enabled {
        return safe;
    }
    let safe_threshold = sanitize_f32(threshold).max(1e-4);
    let safe_drive = sanitize_f32(drive).clamp(0.0, 64.0);
    let driven = safe * safe_drive;
    if driven.abs() >= safe_threshold {
        *clipped_count = clipped_count.saturating_add(1);
    }
    let shaped = safe_threshold * (driven / safe_threshold).tanh();
    sanitize_f32_counted(shaped, non_finite_count)
}
