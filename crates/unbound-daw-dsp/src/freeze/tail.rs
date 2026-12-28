use super::{
    NORMALIZE_PEAK_FLOOR_LINEAR, SILENCE_PEAK_THRESHOLD, SILENCE_WINDOW_FRAMES, TAIL_FADEOUT_FRAMES,
};

pub(super) fn append_truncated_tail_with_fadeout(
    tail_left: &[f32],
    tail_right: &[f32],
    left_out: &mut Vec<f32>,
    right_out: &mut Vec<f32>,
) -> u64 {
    let tail_len = tail_left.len().min(tail_right.len());
    if tail_len == 0 {
        return 0;
    }

    let mut consecutive_silent = 0usize;
    let mut keep_frames = tail_len;
    for i in 0..tail_len {
        let peak = tail_left[i].abs().max(tail_right[i].abs());
        if peak.is_finite() && peak <= SILENCE_PEAK_THRESHOLD {
            consecutive_silent += 1;
            if consecutive_silent >= SILENCE_WINDOW_FRAMES {
                keep_frames = i + 1 - SILENCE_WINDOW_FRAMES;
                break;
            }
        } else {
            consecutive_silent = 0;
        }
    }

    if keep_frames == 0 {
        return 0;
    }

    let start_idx = left_out.len();
    left_out.extend_from_slice(&tail_left[..keep_frames]);
    right_out.extend_from_slice(&tail_right[..keep_frames]);

    let fade_len = keep_frames.min(TAIL_FADEOUT_FRAMES);
    if fade_len > 0 {
        let fade_start = start_idx + keep_frames - fade_len;
        let denom = fade_len as f64;
        for k in 0..fade_len {
            let gain = ((fade_len - 1 - k) as f64) / denom;
            let idx = fade_start + k;
            left_out[idx] = (f64::from(left_out[idx]) * gain) as f32;
            right_out[idx] = (f64::from(right_out[idx]) * gain) as f32;
        }
    }

    keep_frames as u64
}

pub(super) fn apply_peak_normalization(
    left: &mut [f32],
    right: &mut [f32],
    target_peak_dbfs: f32,
) -> f64 {
    let frames = left.len().min(right.len());
    let mut peak_abs = 0.0_f64;
    for i in 0..frames {
        let l = f64::from(left[i]);
        let r = f64::from(right[i]);
        if l.is_finite() {
            peak_abs = peak_abs.max(l.abs());
        }
        if r.is_finite() {
            peak_abs = peak_abs.max(r.abs());
        }
    }

    if !peak_abs.is_finite() || peak_abs <= NORMALIZE_PEAK_FLOOR_LINEAR {
        return 1.0;
    }

    let target_linear = 10_f64.powf(f64::from(target_peak_dbfs) / 20.0);
    let gain = target_linear / peak_abs;
    if !gain.is_finite() || gain <= 0.0 {
        return 1.0;
    }

    for i in 0..frames {
        left[i] = (f64::from(left[i]) * gain) as f32;
        right[i] = (f64::from(right[i]) * gain) as f32;
    }

    gain
}
