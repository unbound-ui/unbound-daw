use super::config::{MAX_PAUT_DELAY_SAMPLES, MAX_PAUT_RT_CHANNELS, PAUT_DENORMAL_FLOOR};

#[inline]
pub(crate) fn sanitize_rf_sample(raw: f32) -> (f32, bool) {
    if !raw.is_finite() {
        return (0.0, true);
    }
    if raw != 0.0 && raw.abs() < PAUT_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (raw, false)
}

#[inline]
pub(crate) fn delay_and_sum_step(
    delay_lines: &mut [[f32; MAX_PAUT_DELAY_SAMPLES]; MAX_PAUT_RT_CHANNELS],
    write_pos: &mut usize,
    channel_rf_inputs: &[&[f32]],
    sample_idx: usize,
    channel_count: usize,
    element_delay_samples: &[usize; MAX_PAUT_RT_CHANNELS],
    element_weights: &[f32; MAX_PAUT_RT_CHANNELS],
) -> (f32, u32) {
    let mut sanitized_count: u32 = 0;
    let wpos = *write_pos;
    let mut sum = 0.0_f32;

    for ch in 0..channel_count {
        let (clean, was_sanitized) = sanitize_rf_sample(channel_rf_inputs[ch][sample_idx]);
        if was_sanitized {
            sanitized_count = sanitized_count.saturating_add(1);
        }
        delay_lines[ch][wpos] = clean;
        let delay = element_delay_samples[ch];
        let rpos = (wpos + MAX_PAUT_DELAY_SAMPLES - delay) % MAX_PAUT_DELAY_SAMPLES;
        let weight = if element_weights[ch].is_finite() {
            element_weights[ch]
        } else {
            0.0
        };
        sum += delay_lines[ch][rpos] * weight;
    }

    let (clean_sum, sum_sanitized) = sanitize_rf_sample(sum);
    if sum_sanitized {
        sanitized_count = sanitized_count.saturating_add(1);
    }

    *write_pos = (wpos + 1) % MAX_PAUT_DELAY_SAMPLES;
    (clean_sum, sanitized_count)
}
