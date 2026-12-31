use crate::hydro_passive_sonar_rt_dsp::config::{MAX_DELAY_LINE_SAMPLES, MAX_HYDRO_RT_CHANNELS};
use crate::hydro_passive_sonar_rt_dsp::filters::{sanitize_sample, sanitize_weight};

#[inline]
pub(crate) fn delay_and_sum_frame(
    delay_lines: &mut [[f32; MAX_DELAY_LINE_SAMPLES]; MAX_HYDRO_RT_CHANNELS],
    write_pos: usize,
    channel_count: usize,
    delay_samples: &[usize; MAX_HYDRO_RT_CHANNELS],
    channel_weights: &[f32; MAX_HYDRO_RT_CHANNELS],
    inputs: &[&[f32]],
    frame_idx: usize,
) -> (f32, u32) {
    let mask = MAX_DELAY_LINE_SAMPLES - 1;
    let mut sum = 0.0_f32;
    let mut sanitized = 0_u32;
    for ch in 0..channel_count {
        let (clean, was_sanitized) = sanitize_sample(inputs[ch][frame_idx]);
        if was_sanitized {
            sanitized = sanitized.saturating_add(1);
        }
        delay_lines[ch][write_pos] = clean;
        let read_pos = (write_pos + MAX_DELAY_LINE_SAMPLES - delay_samples[ch]) & mask;
        let delayed = delay_lines[ch][read_pos];
        sum += delayed * sanitize_weight(channel_weights[ch]);
    }
    let (clean_sum, _) = sanitize_sample(sum);
    (clean_sum, sanitized)
}
