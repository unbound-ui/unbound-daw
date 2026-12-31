pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SanitizeReport {
    pub non_finite_count: u64,
    pub denormal_flushed_count: u64,
}

#[inline]
pub fn sanitize_sample(sample: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample != 0.0 && sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false, true);
    }
    (sample, false, false)
}

#[inline]
pub fn sanitize_slice_in_place(samples: &mut [f32]) -> SanitizeReport {
    let mut report = SanitizeReport::default();
    for sample in samples.iter_mut() {
        let (clean, was_non_finite, was_denormal) = sanitize_sample(*sample);
        *sample = clean;
        if was_non_finite {
            report.non_finite_count = report.non_finite_count.saturating_add(1);
        }
        if was_denormal {
            report.denormal_flushed_count = report.denormal_flushed_count.saturating_add(1);
        }
    }
    report
}

#[inline]
pub fn sanitize_block_in_place(
    channels: &mut [&mut [f32]],
    max_channels: usize,
    max_frames: usize,
) -> SanitizeReport {
    let mut total = SanitizeReport::default();
    let ch_limit = channels.len().min(max_channels);
    for channel in channels.iter_mut().take(ch_limit) {
        let frame_limit = channel.len().min(max_frames);
        let rep = sanitize_slice_in_place(&mut channel[..frame_limit]);
        total.non_finite_count = total.non_finite_count.saturating_add(rep.non_finite_count);
        total.denormal_flushed_count = total
            .denormal_flushed_count
            .saturating_add(rep.denormal_flushed_count);
    }
    total
}
