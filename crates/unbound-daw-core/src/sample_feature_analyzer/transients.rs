use super::types::TransientMarker;

const LOCAL_MEAN_RADIUS: usize = 8;

pub fn extract_transients(
    hf_flux: &[f64],
    hop_samples: usize,
    sample_rate_hz: u32,
    sensitivity: f32,
    min_gap_ms: f32,
    max_transients: usize,
) -> Vec<TransientMarker> {
    if hf_flux.is_empty() || max_transients == 0 || hop_samples == 0 || sample_rate_hz == 0 {
        return Vec::new();
    }

    let global_max = hf_flux.iter().copied().fold(0.0_f64, f64::max);
    if global_max <= 1e-6 {
        return Vec::new();
    }

    let sens = f64::from(sensitivity).clamp(0.0, 1.0);
    let local_scale = 1.9 - 1.3 * sens;
    let abs_floor = global_max * (0.20 - 0.14 * sens);
    let fs = f64::from(sample_rate_hz);
    let min_gap_frames = ((f64::from(min_gap_ms) * 0.001 * fs) / (hop_samples as f64))
        .round()
        .max(1.0) as usize;

    let mut candidates: Vec<(usize, f64)> = Vec::new();
    for i in 0..hf_flux.len() {
        let cur = hf_flux[i];
        if cur < abs_floor {
            continue;
        }
        let prev = if i > 0 { hf_flux[i - 1] } else { 0.0 };
        let next = hf_flux.get(i + 1).copied().unwrap_or(0.0);
        if cur < prev || cur <= next {
            continue;
        }

        let win_start = i.saturating_sub(LOCAL_MEAN_RADIUS);
        let win_end = (i + LOCAL_MEAN_RADIUS + 1).min(hf_flux.len());
        let local_mean = hf_flux[win_start..win_end].iter().copied().sum::<f64>()
            / ((win_end - win_start).max(1) as f64);

        if cur >= local_mean * local_scale {
            if let Some(last) = candidates.last_mut()
                && i.saturating_sub(last.0) < min_gap_frames
            {
                if cur > last.1 {
                    *last = (i, cur);
                }
                continue;
            }
            candidates.push((i, cur));
        }
    }

    if candidates.len() > max_transients {
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        candidates.truncate(max_transients);
        candidates.sort_by_key(|&(idx, _)| idx);
    }

    let mut markers = Vec::with_capacity(candidates.len());
    for (frame_idx, val) in candidates {
        let sample_frame = frame_idx * hop_samples;
        let time_ms = ((sample_frame as f64) * 1000.0 / fs) as f32;
        let strength = (val / global_max).clamp(0.0, 1.0) as f32;
        markers.push(TransientMarker {
            sample_frame,
            time_ms,
            strength,
        });
    }

    markers
}
