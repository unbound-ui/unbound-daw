use super::config::{STC_SLOWNESS_BINS, VDL_TRACE_BINS};

#[inline]
pub fn estimate_bond_index(first_arrival_mv: f32, free_pipe_ref_amplitude: f32) -> f32 {
    if !first_arrival_mv.is_finite()
        || first_arrival_mv <= 0.0
        || !free_pipe_ref_amplitude.is_finite()
        || free_pipe_ref_amplitude <= 0.0
    {
        return 0.0;
    }
    if first_arrival_mv >= free_pipe_ref_amplitude {
        return 0.0;
    }
    let ratio = (free_pipe_ref_amplitude / first_arrival_mv).max(1.0);
    (ratio.log10() * 0.5).clamp(0.0, 1.0)
}

pub fn build_vdl_envelope_bins(
    sonic_ring: &[f32; VDL_TRACE_BINS],
    write_pos: usize,
) -> [f32; VDL_TRACE_BINS] {
    let mut envelope = [0.0_f32; VDL_TRACE_BINS];
    let mut smooth = 0.0_f32;
    let start = write_pos % VDL_TRACE_BINS;
    for (idx, cell) in envelope.iter_mut().enumerate() {
        let ring_idx = (start + idx) % VDL_TRACE_BINS;
        let mag = sonic_ring[ring_idx].abs();
        smooth = if idx == 0 {
            mag
        } else {
            0.35 * mag + 0.65 * smooth
        };
        *cell = if smooth.is_finite() { smooth } else { 0.0 };
    }
    envelope
}

pub fn compute_stc_semblance(
    sonic_ring: &[f32; VDL_TRACE_BINS],
    write_pos: usize,
    min_slowness_us_m: f32,
    max_slowness_us_m: f32,
) -> ([f32; STC_SLOWNESS_BINS], f32, f32) {
    let mut profile = [0.0_f32; STC_SLOWNESS_BINS];
    let mut peak_coherence = 0.0_f32;
    let mut peak_slowness = min_slowness_us_m;
    let start = write_pos % VDL_TRACE_BINS;
    let span = (max_slowness_us_m - min_slowness_us_m).max(1.0e-3);
    let max_bin_denom = (STC_SLOWNESS_BINS.saturating_sub(1)) as f32;
    let stack_count = 4_usize;
    let window_len = 16_usize;

    for (bin, cell) in profile.iter_mut().enumerate() {
        let norm = (bin as f32) / max_bin_denom;
        let slowness = min_slowness_us_m + norm * span;
        let lag_step = 1_usize + (bin * 12) / STC_SLOWNESS_BINS;
        let mut coherent_energy = 0.0_f32;
        let mut total_energy = 0.0_f32;

        for t in 0..window_len {
            let mut sum_amp = 0.0_f32;
            let mut sum_sq = 0.0_f32;
            for ch in 0..stack_count {
                let offset = (t + ch * lag_step) % VDL_TRACE_BINS;
                let sample = sonic_ring[(start + offset) % VDL_TRACE_BINS];
                sum_amp += sample;
                sum_sq += sample * sample;
            }
            coherent_energy += sum_amp * sum_amp;
            total_energy += sum_sq * (stack_count as f32);
        }

        let semblance = if total_energy > 1.0e-12 {
            (coherent_energy / total_energy).clamp(0.0, 1.0)
        } else {
            0.0
        };
        *cell = semblance;
        if semblance > peak_coherence {
            peak_coherence = semblance;
            peak_slowness = slowness;
        }
    }

    (profile, peak_slowness, peak_coherence)
}
