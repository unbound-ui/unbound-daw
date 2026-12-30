pub const DENORMAL_THRESHOLD: f32 = 1.0e-30;
pub const EPSILON_ENERGY: f32 = 1.0e-12;
pub const MIN_DB_FLOOR: f32 = -120.0;
pub const MAX_DB_CEILING: f32 = 24.0;

#[inline]
pub fn sanitize_audio_sample(x: f32) -> (f32, bool) {
    if !x.is_finite() {
        return (0.0, true);
    }
    if x != 0.0 && x.abs() < DENORMAL_THRESHOLD {
        return (0.0, true);
    }
    (x, false)
}

#[inline]
pub fn sanitize_stereo_pair(left: f32, right: f32) -> (f32, f32, u64) {
    let (l, l_bad) = sanitize_audio_sample(left);
    let (r, r_bad) = sanitize_audio_sample(right);
    let count = u64::from(l_bad) + u64::from(r_bad);
    (l, r, count)
}

#[inline]
pub fn energy_to_db(energy: f32) -> f32 {
    if !energy.is_finite() || energy <= EPSILON_ENERGY {
        return MIN_DB_FLOOR;
    }
    (10.0 * energy.log10()).clamp(MIN_DB_FLOOR, MAX_DB_CEILING)
}

#[inline]
pub fn amp_to_db(amp: f32) -> f32 {
    if !amp.is_finite() || amp <= 1.0e-6 {
        return MIN_DB_FLOOR;
    }
    (20.0 * amp.log10()).clamp(MIN_DB_FLOOR, MAX_DB_CEILING)
}

#[inline]
pub fn compute_linear_crest_db(peak_abs: f32, rms_linear: f32) -> f32 {
    if !peak_abs.is_finite() || !rms_linear.is_finite() {
        return 0.0;
    }
    if peak_abs <= 1.0e-9 || rms_linear <= 1.0e-9 {
        return 0.0;
    }
    let ratio = (peak_abs / rms_linear).max(1.0);
    (20.0 * ratio.log10()).clamp(0.0, 60.0)
}

#[inline]
pub fn compute_phase_correlation(ll_sq: f32, rr_sq: f32, lr_prod: f32) -> f32 {
    if !ll_sq.is_finite() || !rr_sq.is_finite() || !lr_prod.is_finite() {
        return 0.0;
    }
    let denom = (ll_sq.max(0.0) * rr_sq.max(0.0)).sqrt();
    if denom <= EPSILON_ENERGY {
        return 0.0;
    }
    (lr_prod / denom).clamp(-1.0, 1.0)
}
