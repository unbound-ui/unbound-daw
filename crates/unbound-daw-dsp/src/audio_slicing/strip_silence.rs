use unbound_daw_core::audio_slicing::{
    MIN_STRIP_THRESHOLD_DB, SlicedAudioRegion, StripSilenceConfig, validate_strip_silence_config,
};

use super::slicer::{AudioSlicingDspError, validate_stereo_and_rate};

const PEAK_BLEND_RATIO: f64 = std::f64::consts::FRAC_1_SQRT_2;

pub fn strip_silence(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    config: &StripSilenceConfig,
) -> Result<Vec<SlicedAudioRegion>, AudioSlicingDspError> {
    validate_strip_silence_config(config)?;
    validate_stereo_and_rate(left, right, sample_rate_hz)?;

    let total_frames = left.len();
    if total_frames == 0 {
        return Ok(Vec::new());
    }

    let open_lin = db_to_linear(config.open_threshold_db);
    let close_lin = db_to_linear(config.close_threshold_db);

    let min_active_frames = ms_to_frames(config.min_active_ms, sample_rate_hz);
    let min_silence_frames = ms_to_frames(config.min_silence_ms, sample_rate_hz);
    let pre_pad_frames = ms_to_frames(config.pre_pad_ms, sample_rate_hz);
    let post_pad_frames = ms_to_frames(config.post_pad_ms, sample_rate_hz);
    let edge_fade_frames = ms_to_frames(config.edge_fade_ms, sample_rate_hz);

    let hop_frames = ms_to_frames(1.0, sample_rate_hz).clamp(8, total_frames);
    let win_frames = (hop_frames * 2).min(total_frames);

    let mut raw_segments: Vec<(usize, usize)> = Vec::new();
    let mut is_active = false;
    let mut active_start = 0_usize;
    let mut silence_run_start: Option<usize> = None;

    let mut pos = 0_usize;
    while pos < total_frames {
        let win_end = (pos + win_frames).min(total_frames);
        let level = window_level(left, right, pos, win_end);

        if !is_active {
            if level >= open_lin {
                is_active = true;
                active_start = pos;
                silence_run_start = None;
            }
        } else if level < close_lin {
            let run_start = *silence_run_start.get_or_insert(pos);
            let silent_len = win_end.saturating_sub(run_start);
            if silent_len >= min_silence_frames {
                let seg_end = run_start.max(active_start);
                if seg_end.saturating_sub(active_start) >= min_active_frames {
                    raw_segments.push((active_start, seg_end));
                }
                is_active = false;
                silence_run_start = None;
            }
        } else {
            silence_run_start = None;
        }

        pos = pos.saturating_add(hop_frames);
    }

    if is_active {
        let seg_end = silence_run_start.unwrap_or(total_frames);
        if seg_end.saturating_sub(active_start) >= min_active_frames {
            raw_segments.push((active_start, seg_end));
        }
    }

    if raw_segments.is_empty() {
        return Ok(Vec::new());
    }

    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(raw_segments.len());
    for (raw_start, raw_end) in raw_segments {
        let padded_start = raw_start.saturating_sub(pre_pad_frames);
        let padded_end = raw_end.saturating_add(post_pad_frames).min(total_frames);
        if padded_start >= padded_end {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && padded_start <= last.1
        {
            if padded_end > last.1 {
                last.1 = padded_end;
            }
        } else {
            merged.push((padded_start, padded_end));
        }
    }

    let mut regions = Vec::with_capacity(merged.len());
    for (start, end) in merged {
        let span = end - start;
        let clamped_fade = edge_fade_frames.min(span / 2) as u32;
        let peak_lin = region_peak(left, right, start, end);
        let peak_db = linear_to_db(peak_lin);
        regions.push(SlicedAudioRegion {
            start_frame: start as u64,
            end_frame: end as u64,
            fade_in_frames: clamped_fade,
            fade_out_frames: clamped_fade,
            peak_db,
        });
    }

    Ok(regions)
}

fn window_level(left: &[f32], right: &[f32], start: usize, end: usize) -> f64 {
    let count = end.saturating_sub(start);
    if count == 0 {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    let mut peak = 0.0_f64;
    for i in start..end {
        let l = sanitize(left[i]).abs();
        let r = sanitize(right[i]).abs();
        let mono = 0.5 * (l + r);
        sum_sq += mono * mono;
        let frame_peak = l.max(r);
        if frame_peak > peak {
            peak = frame_peak;
        }
    }
    let rms = (sum_sq / (count as f64)).sqrt();
    rms.max(peak * PEAK_BLEND_RATIO)
}

fn region_peak(left: &[f32], right: &[f32], start: usize, end: usize) -> f64 {
    let mut peak = 0.0_f64;
    for i in start..end {
        let p = sanitize(left[i]).abs().max(sanitize(right[i]).abs());
        if p > peak {
            peak = p;
        }
    }
    peak
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-6 {
        return MIN_STRIP_THRESHOLD_DB;
    }
    (20.0 * linear.log10()).clamp(MIN_STRIP_THRESHOLD_DB, 0.0)
}

fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> usize {
    ((ms / 1_000.0) * f64::from(sample_rate_hz))
        .round()
        .max(0.0) as usize
}

fn sanitize(sample: f32) -> f64 {
    let v = f64::from(sample);
    if v.is_finite() { v } else { 0.0 }
}
