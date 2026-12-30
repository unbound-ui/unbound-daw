use super::error::LoopSeamDspError;
use super::sanitize_f32;
use super::zero_cross::{ZeroCrossSlope, find_nearest_zero_crossing};

const MIN_VALID_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_VALID_SAMPLE_RATE_HZ: f64 = 384_000.0;
const SILENCE_FLOOR_DBFS: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SilenceTrimBounds {
    pub start_frame: usize,
    pub end_frame: usize,
    pub peak_dbfs: f32,
    pub trimmed_head_frames: usize,
    pub trimmed_tail_frames: usize,
}

pub fn trim_silence_bounds(
    mono_samples: &[f32],
    sample_rate_hz: f64,
    head_threshold_db: f32,
    tail_threshold_db: f32,
    lead_in_frames: usize,
) -> Result<SilenceTrimBounds, LoopSeamDspError> {
    if mono_samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if !sample_rate_hz.is_finite()
        || !(MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(LoopSeamDspError::InvalidSampleRate { sample_rate_hz });
    }
    if !head_threshold_db.is_finite() || head_threshold_db > 0.0 {
        return Err(LoopSeamDspError::InvalidThresholdDb {
            value_db: head_threshold_db,
        });
    }
    if !tail_threshold_db.is_finite() || tail_threshold_db > 0.0 {
        return Err(LoopSeamDspError::InvalidThresholdDb {
            value_db: tail_threshold_db,
        });
    }

    let len = mono_samples.len();
    let mut peak_linear = 0.0_f64;
    for &s in mono_samples {
        let a = (sanitize_f32(s) as f64).abs();
        if a > peak_linear {
            peak_linear = a;
        }
    }
    let peak_dbfs = if peak_linear > 1.0e-12 {
        (20.0 * peak_linear.log10()) as f32
    } else {
        SILENCE_FLOOR_DBFS
    };

    let win = ((sample_rate_hz * 0.001).round() as usize).clamp(1, len);
    let head_thresh_sq = 10.0_f64.powf((head_threshold_db as f64) / 10.0) * (win as f64);
    let tail_thresh_sq = 10.0_f64.powf((tail_threshold_db as f64) / 10.0) * (win as f64);

    let mut running_sq = 0.0_f64;
    let mut first_active: Option<usize> = None;
    for i in 0..len {
        let v = sanitize_f32(mono_samples[i]) as f64;
        running_sq += v * v;
        if i >= win {
            let old = sanitize_f32(mono_samples[i - win]) as f64;
            running_sq = (running_sq - old * old).max(0.0);
        }
        if i + 1 >= win && running_sq >= head_thresh_sq {
            first_active = Some(i + 1 - win);
            break;
        }
    }

    let Some(active_start) = first_active else {
        return Ok(SilenceTrimBounds {
            start_frame: 0,
            end_frame: 0,
            peak_dbfs,
            trimmed_head_frames: len,
            trimmed_tail_frames: 0,
        });
    };

    let mut rev_sq = 0.0_f64;
    let mut last_active_end = len;
    for rev in 0..len {
        let idx = len - 1 - rev;
        let v = sanitize_f32(mono_samples[idx]) as f64;
        rev_sq += v * v;
        if rev >= win {
            let old = sanitize_f32(mono_samples[idx + win]) as f64;
            rev_sq = (rev_sq - old * old).max(0.0);
        }
        if rev + 1 >= win && rev_sq >= tail_thresh_sq {
            last_active_end = (idx + win).min(len);
            break;
        }
    }

    let raw_start = active_start.saturating_sub(lead_in_frames);
    let snapped_start = if len >= 2 && raw_start > 0 {
        find_nearest_zero_crossing(mono_samples, raw_start, win, ZeroCrossSlope::Either)
            .unwrap_or(raw_start)
            .min(active_start)
    } else {
        raw_start
    };

    let snapped_end = if len >= 2 && last_active_end < len {
        let target = last_active_end.min(len - 1);
        find_nearest_zero_crossing(mono_samples, target, win, ZeroCrossSlope::Either)
            .unwrap_or(target)
            .max(last_active_end)
            .min(len)
    } else {
        last_active_end.min(len)
    };

    let start_frame = snapped_start.min(snapped_end.saturating_sub(1));
    let end_frame = snapped_end.max((start_frame + 1).min(len));

    Ok(SilenceTrimBounds {
        start_frame,
        end_frame,
        peak_dbfs,
        trimmed_head_frames: start_frame,
        trimmed_tail_frames: len.saturating_sub(end_frame),
    })
}
