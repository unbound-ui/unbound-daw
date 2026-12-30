use serde::{Deserialize, Serialize};

use super::yin_mpm::{PitchContour, PitchContourFrame};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlobSegmentConfig {
    pub pitch_jump_cents: i32,
    pub min_blob_ms: u16,
    pub max_unvoiced_bridge_ms: u16,
    pub sibilance_zcr_threshold: f32,
    pub sibilance_hfr_threshold: f32,
}

impl Default for BlobSegmentConfig {
    fn default() -> Self {
        Self {
            pitch_jump_cents: 65,
            min_blob_ms: 35,
            max_unvoiced_bridge_ms: 25,
            sibilance_zcr_threshold: 0.18,
            sibilance_hfr_threshold: 0.45,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlannedPitchBlob {
    pub blob_index: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub center_midi_cents: i32,
    pub drift_slope_cents: i16,
    pub vibrato_depth_cents: u16,
    pub vibrato_rate_mhz: u16,
    pub leading_unvoiced_frames: u32,
    pub trailing_breath_frames: u32,
    pub mean_confidence: f32,
}

fn is_active_unvoiced(frame: &PitchContourFrame, cfg: &BlobSegmentConfig) -> bool {
    !frame.is_voiced
        && (frame.rms_energy > 1e-4
            || frame.zcr >= cfg.sibilance_zcr_threshold
            || frame.high_freq_ratio >= cfg.sibilance_hfr_threshold)
}

pub fn segment_pitch_blobs(
    contour: &PitchContour,
    cfg: &BlobSegmentConfig,
) -> Vec<PlannedPitchBlob> {
    if contour.frames.is_empty() || contour.sample_rate == 0 || contour.hop_frames == 0 {
        return Vec::new();
    }

    let frame_ms = (contour.hop_frames as f64 * 1000.0) / (contour.sample_rate as f64);
    let min_blob_frames = ((cfg.min_blob_ms as f64) / frame_ms).ceil().max(1.0) as usize;
    let max_bridge_frames = ((cfg.max_unvoiced_bridge_ms as f64) / frame_ms)
        .floor()
        .max(0.0) as usize;
    let jump_threshold = cfg.pitch_jump_cents.max(1);
    let confirm_len = min_blob_frames.clamp(2, 4);

    let frames = &contour.frames;
    let n = frames.len();
    let mut effective_voiced: Vec<bool> = frames.iter().map(|f| f.is_voiced).collect();

    if max_bridge_frames > 0 {
        let mut i = 0usize;
        while i < n {
            if !effective_voiced[i] {
                let gap_start = i;
                while i < n && !effective_voiced[i] {
                    i += 1;
                }
                let gap_end = i;
                let gap_len = gap_end - gap_start;
                if gap_start > 0
                    && gap_end < n
                    && gap_len <= max_bridge_frames
                    && (frames[gap_start - 1].midi_cents - frames[gap_end].midi_cents).abs()
                        < jump_threshold
                {
                    for slot in effective_voiced.iter_mut().take(gap_end).skip(gap_start) {
                        *slot = true;
                    }
                }
            } else {
                i += 1;
            }
        }
    }

    let mut raw_ranges: Vec<(usize, usize)> = Vec::new();
    let mut idx = 0usize;
    while idx < n {
        if !effective_voiced[idx] {
            idx += 1;
            continue;
        }
        let mut seg_start = idx;
        let mut seg_pitch_sum = if frames[idx].is_voiced {
            frames[idx].midi_cents as i64
        } else {
            0
        };
        let mut seg_pitch_cnt = usize::from(frames[idx].is_voiced);
        idx += 1;

        while idx < n && effective_voiced[idx] {
            if frames[idx].is_voiced && seg_pitch_cnt > 0 {
                let ref_cents = (seg_pitch_sum / seg_pitch_cnt as i64) as i32;
                let cur_cents = frames[idx].midi_cents;
                if (cur_cents - ref_cents).abs() >= jump_threshold
                    && is_sustained_jump(
                        frames,
                        &effective_voiced,
                        idx,
                        ref_cents,
                        jump_threshold,
                        confirm_len,
                    )
                {
                    raw_ranges.push((seg_start, idx - 1));
                    seg_start = idx;
                    seg_pitch_sum = cur_cents as i64;
                    seg_pitch_cnt = 1;
                    idx += 1;
                    continue;
                }
                seg_pitch_sum += cur_cents as i64;
                seg_pitch_cnt += 1;
            }
            idx += 1;
        }
        raw_ranges.push((seg_start, idx - 1));
    }

    let filtered_ranges: Vec<(usize, usize)> = raw_ranges
        .into_iter()
        .filter(|&(s, e)| {
            let voiced_cnt = (s..=e).filter(|&k| frames[k].is_voiced).count();
            voiced_cnt >= min_blob_frames
        })
        .collect();

    let mut blobs = Vec::with_capacity(filtered_ranges.len());
    for (b_idx, &(s, e)) in filtered_ranges.iter().enumerate() {
        let prev_end_plus_one = if b_idx > 0 {
            filtered_ranges[b_idx - 1].1 + 1
        } else {
            0
        };
        let next_start = if b_idx + 1 < filtered_ranges.len() {
            filtered_ranges[b_idx + 1].0
        } else {
            n
        };

        let mut leading_count = 0usize;
        let mut k = s;
        while k > prev_end_plus_one {
            let probe = k - 1;
            if b_idx > 0 && probe < (prev_end_plus_one + s) / 2 {
                break;
            }
            if is_active_unvoiced(&frames[probe], cfg) {
                leading_count += 1;
                k -= 1;
            } else {
                break;
            }
        }

        let mut trailing_count = 0usize;
        let mut m = e + 1;
        while m < next_start {
            if b_idx + 1 < filtered_ranges.len() && m >= (e + 1 + next_start) / 2 {
                break;
            }
            if is_active_unvoiced(&frames[m], cfg) {
                trailing_count += 1;
                m += 1;
            } else {
                break;
            }
        }

        let voiced_points: Vec<(usize, i32, f32)> = (s..=e)
            .filter_map(|i| {
                if frames[i].is_voiced {
                    Some((i - s, frames[i].midi_cents, frames[i].confidence))
                } else {
                    None
                }
            })
            .collect();

        let (
            center_midi_cents,
            drift_slope_cents,
            vibrato_depth_cents,
            vibrato_rate_mhz,
            mean_confidence,
        ) = decompose_blob_features(&voiced_points, frame_ms);

        let start_frame = frames[s].frame_index;
        let end_frame = frames[e]
            .frame_index
            .saturating_add(contour.hop_frames as u64);

        blobs.push(PlannedPitchBlob {
            blob_index: b_idx as u32,
            start_frame,
            end_frame,
            center_midi_cents,
            drift_slope_cents,
            vibrato_depth_cents,
            vibrato_rate_mhz,
            leading_unvoiced_frames: (leading_count * contour.hop_frames) as u32,
            trailing_breath_frames: (trailing_count * contour.hop_frames) as u32,
            mean_confidence,
        });
    }

    blobs
}

fn is_sustained_jump(
    frames: &[PitchContourFrame],
    effective_voiced: &[bool],
    start: usize,
    ref_cents: i32,
    jump_threshold: i32,
    confirm_len: usize,
) -> bool {
    let n = frames.len();
    let base_new = frames[start].midi_cents;
    let mut confirmed = 0usize;
    let mut k = start;
    while k < n && confirmed < confirm_len {
        if !effective_voiced[k] {
            return false;
        }
        if frames[k].is_voiced {
            let c = frames[k].midi_cents;
            if (c - ref_cents).abs() < jump_threshold {
                return false;
            }
            if (c - base_new).abs() >= jump_threshold {
                return false;
            }
            confirmed += 1;
        }
        k += 1;
    }
    confirmed >= confirm_len
}

fn decompose_blob_features(
    points: &[(usize, i32, f32)],
    frame_ms: f64,
) -> (i32, i16, u16, u16, f32) {
    if points.is_empty() {
        return (0, 0, 0, 0, 0.0);
    }

    let mean_conf =
        (points.iter().map(|&(_, _, c)| c as f64).sum::<f64>() / points.len() as f64) as f32;

    let trim_slice = if points.len() >= 6 {
        &points[1..points.len() - 1]
    } else {
        points
    };
    let m = trim_slice.len();
    let t_mean = trim_slice.iter().map(|&(t, _, _)| t as f64).sum::<f64>() / m as f64;
    let y_mean = trim_slice.iter().map(|&(_, y, _)| y as f64).sum::<f64>() / m as f64;

    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for &(t, y, _) in trim_slice {
        let dt = t as f64 - t_mean;
        let dy = y as f64 - y_mean;
        num += dt * dy;
        den += dt * dt;
    }
    let slope_per_frame = if den > 1e-12 { num / den } else { 0.0 };
    let span_frames = trim_slice
        .last()
        .map(|&(t, _, _)| t)
        .unwrap_or(0)
        .saturating_sub(trim_slice.first().map(|&(t, _, _)| t).unwrap_or(0));

    let center_midi_cents = y_mean.round() as i32;
    let drift_total = slope_per_frame * span_frames as f64;
    let drift_slope_cents = drift_total.round().clamp(-200.0, 200.0) as i16;

    let mut residuals = Vec::with_capacity(m);
    let mut res_sq_sum = 0.0_f64;
    for &(t, y, _) in trim_slice {
        let pred = y_mean + slope_per_frame * (t as f64 - t_mean);
        let r = y as f64 - pred;
        res_sq_sum += r * r;
        residuals.push(r);
    }
    let rms_res = (res_sq_sum / m as f64).sqrt();
    let depth = (rms_res * std::f64::consts::SQRT_2)
        .round()
        .clamp(0.0, 1200.0) as u16;

    let duration_sec = (span_frames as f64 * frame_ms) / 1000.0;
    let rate_mhz = if depth >= 5 && duration_sec >= 0.08 && residuals.len() >= 4 {
        let mut pos_crossings = 0usize;
        for w in residuals.windows(2) {
            if w[0] <= 0.0 && w[1] > 0.0 {
                pos_crossings += 1;
            }
        }
        let hz = pos_crossings as f64 / duration_sec;
        (hz * 1000.0).round().clamp(0.0, 20_000.0) as u16
    } else {
        0
    };

    (
        center_midi_cents,
        drift_slope_cents,
        depth,
        rate_mhz,
        mean_conf,
    )
}
