use serde::{Deserialize, Serialize};

use super::error::PlannerError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VocalTrackAnalysis {
    pub sample_rate: u32,
    pub hop_frames: usize,
    pub energy_env: Vec<f32>,
    pub midi_cents: Vec<i32>,
    pub is_voiced: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MultitrackAlignRule {
    pub max_warp_ms: u16,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub anchor_step_ms: u16,
}

impl Default for MultitrackAlignRule {
    fn default() -> Self {
        Self {
            max_warp_ms: 250,
            time_tightness: 1.0,
            pitch_tightness: 1.0,
            anchor_step_ms: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedWarpAnchor {
    pub guide_frame: u64,
    pub dub_frame: u64,
    pub pitch_delta_cents: i16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultitrackAlignPlan {
    pub anchors: Vec<PlannedWarpAnchor>,
    pub mean_abs_time_error_ms: f32,
    pub max_abs_time_error_ms: f32,
}

struct CoarseFeature {
    sample_frame: u64,
    norm_energy: f64,
    onset_flux: f64,
    midi_cents: i32,
    is_voiced: bool,
}

pub fn plan_multitrack_vocal_alignment(
    guide: &VocalTrackAnalysis,
    dub: &VocalTrackAnalysis,
    cfg: &MultitrackAlignRule,
) -> Result<MultitrackAlignPlan, PlannerError> {
    validate_track(guide)?;
    validate_track(dub)?;

    if guide.sample_rate != dub.sample_rate {
        return Err(PlannerError::SampleRateMismatch {
            guide: guide.sample_rate,
            dub: dub.sample_rate,
        });
    }
    if guide.hop_frames != dub.hop_frames {
        return Err(PlannerError::HopFramesMismatch {
            guide: guide.hop_frames,
            dub: dub.hop_frames,
        });
    }
    if cfg.anchor_step_ms == 0 {
        return Err(PlannerError::InvalidConfig(
            "anchor_step_ms must be positive",
        ));
    }
    if !cfg.time_tightness.is_finite() || !cfg.pitch_tightness.is_finite() {
        return Err(PlannerError::InvalidConfig(
            "tightness parameters must be finite",
        ));
    }

    let frame_ms = (guide.hop_frames as f64 * 1000.0) / (guide.sample_rate as f64);
    let step_frames = ((cfg.anchor_step_ms as f64) / frame_ms).round().max(1.0) as usize;

    let g_feat = build_coarse_features(guide, step_frames);
    let d_feat = build_coarse_features(dub, step_frames);
    let g_len = g_feat.len();
    let d_len = d_feat.len();

    let coarse_ms = step_frames as f64 * frame_ms;
    let base_band = ((cfg.max_warp_ms as f64) / coarse_ms).ceil().max(1.0) as usize;
    let band = base_band.max(g_len.abs_diff(d_len) + 2);

    let inf = 1e30_f64;
    let mut dp = vec![inf; g_len * d_len];
    let mut back = vec![0u8; g_len * d_len];

    let idx = |i: usize, j: usize| -> usize { i * d_len + j };

    for i in 0..g_len {
        let center_j = if g_len > 1 {
            (i * (d_len - 1)) / (g_len - 1)
        } else {
            0
        };
        let j_min = center_j.saturating_sub(band);
        let j_max = (center_j + band).min(d_len - 1);

        for j in j_min..=j_max {
            let cost = frame_distance(&g_feat[i], &d_feat[j]);
            if i == 0 && j == 0 {
                dp[0] = cost;
                back[0] = 0;
                continue;
            }
            let mut best_prev = inf;
            let mut best_dir = 0u8;

            if i > 0 && j > 0 {
                let c_diag = dp[idx(i - 1, j - 1)];
                if c_diag < best_prev {
                    best_prev = c_diag;
                    best_dir = 0;
                }
            }
            if i > 0 {
                let c_up = dp[idx(i - 1, j)] + 0.015;
                if c_up < best_prev {
                    best_prev = c_up;
                    best_dir = 1;
                }
            }
            if j > 0 {
                let c_left = dp[idx(i, j - 1)] + 0.015;
                if c_left < best_prev {
                    best_prev = c_left;
                    best_dir = 2;
                }
            }

            if best_prev < inf * 0.5 {
                dp[idx(i, j)] = cost + best_prev;
                back[idx(i, j)] = best_dir;
            }
        }
    }

    let mut path: Vec<(usize, usize)> = Vec::with_capacity(g_len + d_len);
    let mut ci = g_len - 1;
    let mut cj = d_len - 1;
    path.push((ci, cj));
    while ci > 0 || cj > 0 {
        let dir = back[idx(ci, cj)];
        if dir == 0 && ci > 0 && cj > 0 {
            ci -= 1;
            cj -= 1;
        } else if dir == 1 && ci > 0 {
            ci -= 1;
        } else if cj > 0 {
            cj -= 1;
        } else if ci > 0 {
            ci -= 1;
        } else {
            break;
        }
        path.push((ci, cj));
    }
    path.reverse();

    let mut mapped_j_sum = vec![0.0_f64; g_len];
    let mut mapped_j_cnt = vec![0usize; g_len];
    for &(pi, pj) in &path {
        mapped_j_sum[pi] += pj as f64;
        mapped_j_cnt[pi] += 1;
    }

    let time_tight = cfg.time_tightness.clamp(0.0, 1.0) as f64;
    let pitch_tight = cfg.pitch_tightness.clamp(0.0, 1.0) as f64;
    let coarse_samples = (step_frames * guide.hop_frames) as f64;

    let mut anchors: Vec<PlannedWarpAnchor> = Vec::with_capacity(g_len);
    for i in 0..g_len {
        let j_avg = if mapped_j_cnt[i] > 0 {
            mapped_j_sum[i] / mapped_j_cnt[i] as f64
        } else {
            i as f64
        };
        let guide_frame = g_feat[i].sample_frame;
        let raw_dub_frame = j_avg * coarse_samples;
        let blended_dub_frame = (guide_frame as f64
            + time_tight * (raw_dub_frame - guide_frame as f64))
            .round()
            .max(0.0) as u64;

        let j_nearest = (j_avg.round() as usize).min(d_len - 1);
        let pitch_delta_cents = if g_feat[i].is_voiced && d_feat[j_nearest].is_voiced {
            let delta = (g_feat[i].midi_cents - d_feat[j_nearest].midi_cents) as f64 * pitch_tight;
            delta.round().clamp(-2400.0, 2400.0) as i16
        } else {
            0
        };

        if let Some(last) = anchors.last() {
            if guide_frame <= last.guide_frame {
                continue;
            }
            if blended_dub_frame <= last.dub_frame {
                continue;
            }
        }
        anchors.push(PlannedWarpAnchor {
            guide_frame,
            dub_frame: blended_dub_frame,
            pitch_delta_cents,
        });
    }

    if anchors.is_empty() {
        anchors.push(PlannedWarpAnchor {
            guide_frame: 0,
            dub_frame: 0,
            pitch_delta_cents: 0,
        });
    }

    let (mean_abs_time_error_ms, max_abs_time_error_ms) =
        estimate_residual_time_error_ms(guide, dub, &anchors);

    Ok(MultitrackAlignPlan {
        anchors,
        mean_abs_time_error_ms,
        max_abs_time_error_ms,
    })
}

fn validate_track(track: &VocalTrackAnalysis) -> Result<(), PlannerError> {
    if track.sample_rate == 0 {
        return Err(PlannerError::InvalidSampleRate(0));
    }
    if track.hop_frames == 0 {
        return Err(PlannerError::InvalidConfig("hop_frames must be positive"));
    }
    let n = track.energy_env.len();
    if n == 0 {
        return Err(PlannerError::EmptyInput);
    }
    if track.midi_cents.len() != n {
        return Err(PlannerError::LengthMismatch {
            field: "midi_cents",
            expected: n,
            actual: track.midi_cents.len(),
        });
    }
    if track.is_voiced.len() != n {
        return Err(PlannerError::LengthMismatch {
            field: "is_voiced",
            expected: n,
            actual: track.is_voiced.len(),
        });
    }
    for (index, &val) in track.energy_env.iter().enumerate() {
        if !val.is_finite() {
            return Err(PlannerError::NonFiniteInput { index });
        }
    }
    Ok(())
}

fn build_coarse_features(track: &VocalTrackAnalysis, step_frames: usize) -> Vec<CoarseFeature> {
    let n = track.energy_env.len();
    let max_e = track
        .energy_env
        .iter()
        .copied()
        .fold(0.0_f32, f32::max)
        .max(1e-6) as f64;

    let mut out = Vec::new();
    let mut prev_e = 0.0_f64;
    let mut start = 0usize;
    while start < n {
        let end = (start + step_frames).min(n);
        let cnt = (end - start) as f64;
        let mut e_sum = 0.0_f64;
        let mut c_sum = 0.0_f64;
        let mut v_cnt = 0usize;
        for k in start..end {
            e_sum += track.energy_env[k].max(0.0) as f64 / max_e;
            if track.is_voiced[k] {
                c_sum += track.midi_cents[k] as f64;
                v_cnt += 1;
            }
        }
        let norm_e = e_sum / cnt;
        let flux = (norm_e - prev_e).max(0.0);
        prev_e = norm_e;
        let is_voiced = v_cnt * 2 >= (end - start);
        let midi_cents = if v_cnt > 0 {
            (c_sum / v_cnt as f64).round() as i32
        } else {
            0
        };
        out.push(CoarseFeature {
            sample_frame: (start * track.hop_frames) as u64,
            norm_energy: norm_e,
            onset_flux: flux,
            midi_cents,
            is_voiced,
        });
        start += step_frames;
    }
    out
}

fn frame_distance(g: &CoarseFeature, d: &CoarseFeature) -> f64 {
    let e_diff = (g.norm_energy - d.norm_energy).abs();
    let flux_diff = (g.onset_flux - d.onset_flux).abs();
    let v_diff = if g.is_voiced == d.is_voiced {
        0.0
    } else {
        0.35
    };
    let p_diff = if g.is_voiced && d.is_voiced {
        ((g.midi_cents - d.midi_cents).abs() as f64 / 300.0).min(2.0)
    } else {
        0.0
    };
    e_diff + 1.5 * flux_diff + v_diff + 0.6 * p_diff
}

fn interpolate_dub_frame(anchors: &[PlannedWarpAnchor], guide_frame: u64) -> f64 {
    if anchors.is_empty() {
        return guide_frame as f64;
    }
    if guide_frame <= anchors[0].guide_frame {
        return anchors[0].dub_frame as f64;
    }
    let last_idx = anchors.len() - 1;
    if guide_frame >= anchors[last_idx].guide_frame {
        return anchors[last_idx].dub_frame as f64;
    }
    let pos = anchors.partition_point(|a| a.guide_frame < guide_frame);
    let hi = pos.min(last_idx);
    let lo = hi.saturating_sub(1);
    let a = anchors[lo];
    let b = anchors[hi];
    let span = b.guide_frame.saturating_sub(a.guide_frame);
    if span == 0 {
        return a.dub_frame as f64;
    }
    let t = (guide_frame.saturating_sub(a.guide_frame)) as f64 / span as f64;
    a.dub_frame as f64 + t * (b.dub_frame as f64 - a.dub_frame as f64)
}

fn estimate_residual_time_error_ms(
    guide: &VocalTrackAnalysis,
    dub: &VocalTrackAnalysis,
    anchors: &[PlannedWarpAnchor],
) -> (f32, f32) {
    let n = guide.energy_env.len();
    let d_len = dub.energy_env.len();
    if n < 4 || d_len < 4 {
        return (0.0, 0.0);
    }

    let frame_ms = (guide.hop_frames as f64 * 1000.0) / (guide.sample_rate as f64);
    let mut warped_dub = vec![0.0_f64; n];
    for (i, slot) in warped_dub.iter_mut().enumerate() {
        let g_sample = (i * guide.hop_frames) as u64;
        let d_sample = interpolate_dub_frame(anchors, g_sample);
        let d_idx_f = (d_sample / dub.hop_frames as f64).clamp(0.0, (d_len - 1) as f64);
        let lo = d_idx_f.floor() as usize;
        let hi = (lo + 1).min(d_len - 1);
        let frac = d_idx_f - lo as f64;
        *slot = dub.energy_env[lo] as f64 * (1.0 - frac) + dub.energy_env[hi] as f64 * frac;
    }

    let max_lag = ((40.0 / frame_ms).round() as isize).clamp(1, 16);
    let win = ((120.0 / frame_ms).round() as usize).clamp(4, n);
    let stride = (win / 2).max(1);

    let mut sum_err = 0.0_f64;
    let mut max_err = 0.0_f64;
    let mut cnt = 0usize;

    let mut w_start = 0usize;
    while w_start + win <= n {
        let mut g_energy = 0.0_f64;
        for &val in guide.energy_env.iter().skip(w_start).take(win) {
            g_energy += val.max(0.0) as f64;
        }
        if g_energy > 1e-4 * win as f64 {
            let mut best_lag = 0isize;
            let mut best_score = f64::INFINITY;
            for lag in -max_lag..=max_lag {
                let mut diff_sum = 0.0_f64;
                let mut valid = 0usize;
                for (k, &g_val) in guide.energy_env.iter().enumerate().skip(w_start).take(win) {
                    let dk = k as isize + lag;
                    if dk >= 0 && (dk as usize) < n {
                        diff_sum += (g_val as f64 - warped_dub[dk as usize]).abs();
                        valid += 1;
                    }
                }
                if valid > 0 {
                    let score = diff_sum / valid as f64;
                    if score < best_score {
                        best_score = score;
                        best_lag = lag;
                    }
                }
            }
            let err_ms = (best_lag.unsigned_abs() as f64) * frame_ms;
            sum_err += err_ms;
            if err_ms > max_err {
                max_err = err_ms;
            }
            cnt += 1;
        }
        w_start += stride;
    }

    if cnt == 0 {
        (0.0, 0.0)
    } else {
        ((sum_err / cnt as f64) as f32, max_err as f32)
    }
}
