#[inline]
pub fn dbfs_to_linear(dbfs: f32) -> f32 {
    10.0_f32.powf(dbfs * 0.05)
}

#[inline]
pub fn linear_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1.0e-6 {
        -120.0
    } else {
        (20.0 * linear.log10()).max(-120.0)
    }
}

#[inline]
pub fn release_coeff_per_sample(release_ms: f32, sample_rate_hz: f32) -> f32 {
    let clamped_ms = if release_ms.is_finite() {
        release_ms.clamp(5.0, 500.0)
    } else {
        80.0
    };
    let samples = (clamped_ms * 0.001 * sample_rate_hz).max(1.0);
    (-1.0 / samples).exp()
}

#[inline]
pub fn process_shock_limiter_sample(
    sample: f32,
    env: &mut f32,
    in_reduction: &mut bool,
    trigger_count: &mut u32,
    ceiling_linear: f32,
    release_coeff: f32,
) -> (f32, f32) {
    let abs_sample = sample.abs();
    if abs_sample > *env {
        *env = abs_sample;
    } else {
        *env *= release_coeff;
        if *env < 1.0e-20 {
            *env = 0.0;
        }
    }
    let gain = if *env > ceiling_linear && *env > 0.0 {
        ceiling_linear / *env
    } else {
        1.0
    };
    let reducing = gain < 0.9999;
    if reducing && !*in_reduction {
        *trigger_count = trigger_count.saturating_add(1);
    }
    *in_reduction = reducing;
    (sample * gain, gain)
}
