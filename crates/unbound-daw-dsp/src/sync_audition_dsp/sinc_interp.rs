use super::types::sanitize_sample;

#[inline]
fn fetch_sample(buf: &[f32], len: usize, idx: isize, loop_enabled: bool) -> f32 {
    if len == 0 || buf.is_empty() {
        return 0.0;
    }
    let effective_len = len.min(buf.len());
    if effective_len == 0 {
        return 0.0;
    }
    if loop_enabled {
        let wrapped = idx.rem_euclid(effective_len as isize) as usize;
        sanitize_sample(buf[wrapped])
    } else if idx < 0 || idx >= effective_len as isize {
        0.0
    } else {
        sanitize_sample(buf[idx as usize])
    }
}

#[inline]
pub fn hermite4_eval(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let t = if frac.is_finite() {
        frac.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    sanitize_sample(((c3 * t + c2) * t + c1) * t + c0)
}

#[inline]
pub fn sample_mono_hermite(buf: &[f32], len: usize, pos: f64, loop_enabled: bool) -> f32 {
    if len == 0 || !pos.is_finite() {
        return 0.0;
    }
    let base = pos.floor();
    let idx = base as isize;
    let frac = (pos - base) as f32;
    let y0 = fetch_sample(buf, len, idx - 1, loop_enabled);
    let y1 = fetch_sample(buf, len, idx, loop_enabled);
    let y2 = fetch_sample(buf, len, idx + 1, loop_enabled);
    let y3 = fetch_sample(buf, len, idx + 2, loop_enabled);
    hermite4_eval(y0, y1, y2, y3, frac)
}

#[inline]
pub fn sample_stereo_hermite(
    left: &[f32],
    right: &[f32],
    len: usize,
    pos: f64,
    loop_enabled: bool,
) -> (f32, f32) {
    (
        sample_mono_hermite(left, len, pos, loop_enabled),
        sample_mono_hermite(right, len, pos, loop_enabled),
    )
}
