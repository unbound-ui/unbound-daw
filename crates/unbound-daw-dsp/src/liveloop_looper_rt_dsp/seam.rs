pub const LOOPER_DEFAULT_CROSSFADE_SAMPLES: usize = 128;

#[inline]
pub fn seam_blend_sample(
    prev_out: f32,
    target_out: f32,
    seam_remaining: usize,
    seam_total: usize,
) -> f32 {
    if seam_remaining == 0 || seam_total == 0 {
        return target_out;
    }
    let clamped_remaining = seam_remaining.min(seam_total);
    let progress = (seam_total - clamped_remaining + 1) as f32 / (seam_total + 1) as f32;
    let alpha = 0.5 - 0.5 * (progress * core::f32::consts::PI).cos();
    prev_out + (target_out - prev_out) * alpha
}

#[inline]
pub fn compute_seam_span(crossfade_samples: usize, loop_length: usize) -> usize {
    if crossfade_samples == 0 || loop_length == 0 {
        return 0;
    }
    crossfade_samples.min(loop_length)
}
