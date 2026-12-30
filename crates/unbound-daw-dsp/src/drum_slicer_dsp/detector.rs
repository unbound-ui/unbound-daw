use crate::drum_slicer_dsp::fft::{
    build_periodic_hann_window, build_twiddle_tables, fft_radix2_magnitudes, normalize_fft_size,
};
use crate::drum_slicer_dsp::types::{
    DEFAULT_BASE_MIDI_PITCH, DetectedDrumSlice, DrumSliceAutoMapResult, DrumSlicerConfig,
    MAX_ANALYSIS_FRAMES, MAX_SLICES, MAX_WSOLA_WINDOW, SILENCE_FLOOR_LINEAR, sanitize_f32,
};

#[derive(Debug, Clone)]
pub struct DrumSlicerWorkspace {
    pub(crate) fft_size: usize,
    pub(crate) hann_window: Vec<f32>,
    pub(crate) twiddle_cos: Vec<f32>,
    pub(crate) twiddle_sin: Vec<f32>,
    pub(crate) fft_real: Vec<f32>,
    pub(crate) fft_imag: Vec<f32>,
    pub(crate) prev_mag: Vec<f32>,
    pub(crate) curr_mag: Vec<f32>,
    pub(crate) energy_diff: Vec<f32>,
    pub(crate) spectral_flux: Vec<f32>,
    pub(crate) onset_curve: Vec<f32>,
    pub(crate) onset_frames: Vec<usize>,
    pub(crate) candidate_frames: Vec<usize>,
    pub(crate) candidate_strengths: Vec<f32>,
    pub(crate) wsola_window: Vec<f32>,
}

impl DrumSlicerWorkspace {
    pub fn new(max_fft_size: usize) -> Self {
        let fft_size = normalize_fft_size(max_fft_size);
        let hann_window = build_periodic_hann_window(fft_size);
        let (twiddle_cos, twiddle_sin) = build_twiddle_tables(fft_size);
        let bins = fft_size / 2 + 1;
        Self {
            fft_size,
            hann_window,
            twiddle_cos,
            twiddle_sin,
            fft_real: vec![0.0_f32; fft_size],
            fft_imag: vec![0.0_f32; fft_size],
            prev_mag: vec![0.0_f32; bins],
            curr_mag: vec![0.0_f32; bins],
            energy_diff: vec![0.0_f32; MAX_ANALYSIS_FRAMES],
            spectral_flux: vec![0.0_f32; MAX_ANALYSIS_FRAMES],
            onset_curve: vec![0.0_f32; MAX_ANALYSIS_FRAMES],
            onset_frames: vec![0_usize; MAX_ANALYSIS_FRAMES],
            candidate_frames: vec![0_usize; MAX_ANALYSIS_FRAMES],
            candidate_strengths: vec![0.0_f32; MAX_ANALYSIS_FRAMES],
            wsola_window: vec![0.0_f32; MAX_WSOLA_WINDOW],
        }
    }

    pub const fn fft_size(&self) -> usize {
        self.fft_size
    }

    pub fn clear_analysis_buffers(&mut self) {
        self.prev_mag.fill(0.0);
        self.curr_mag.fill(0.0);
    }
}

pub fn snap_to_zero_crossing(samples: &[f32], frame_idx: usize, max_radius_frames: usize) -> usize {
    if samples.is_empty() {
        return 0;
    }
    let last_idx = samples.len() - 1;
    let center = frame_idx.min(last_idx);
    let lo = center.saturating_sub(max_radius_frames);
    let hi = center.saturating_add(max_radius_frames).min(last_idx);

    let mut best_rising: Option<(usize, usize, f32)> = None;
    let mut best_any_cross: Option<(usize, usize, f32)> = None;
    let mut best_min_abs = (center, sanitize_f32(samples[center]).abs());

    for i in lo..=hi {
        let curr = sanitize_f32(samples[i]);
        let curr_abs = curr.abs();
        let dist = i.abs_diff(center);

        if curr_abs < best_min_abs.1
            || ((curr_abs - best_min_abs.1).abs() <= 1e-9 && dist < best_min_abs.0.abs_diff(center))
        {
            best_min_abs = (i, curr_abs);
        }

        if i > 0 {
            let prev_raw = sanitize_f32(samples[i - 1]);
            let prev = if prev_raw.abs() <= 1e-7 {
                0.0
            } else {
                prev_raw
            };
            let curr_z = if curr_abs <= 1e-7 { 0.0 } else { curr };
            let is_rising = (prev < 0.0 && curr_z >= 0.0) || (prev <= 0.0 && curr_z > 0.0);
            let is_falling = (prev > 0.0 && curr_z <= 0.0) || (prev >= 0.0 && curr_z < 0.0);

            if is_rising {
                let replace = match best_rising {
                    None => true,
                    Some((b_idx, b_dist, b_abs)) => {
                        dist < b_dist
                            || (dist == b_dist && curr_abs < b_abs)
                            || (dist == b_dist && (curr_abs - b_abs).abs() <= 1e-9 && i < b_idx)
                    }
                };
                if replace {
                    best_rising = Some((i, dist, curr_abs));
                }
            }

            if is_rising || is_falling {
                let replace = match best_any_cross {
                    None => true,
                    Some((b_idx, b_dist, b_abs)) => {
                        dist < b_dist
                            || (dist == b_dist && curr_abs < b_abs)
                            || (dist == b_dist && (curr_abs - b_abs).abs() <= 1e-9 && i < b_idx)
                    }
                };
                if replace {
                    best_any_cross = Some((i, dist, curr_abs));
                }
            }
        }
    }

    if let Some((idx, _, _)) = best_rising {
        idx
    } else if let Some((idx, _, _)) = best_any_cross {
        idx
    } else {
        best_min_abs.0
    }
}

fn refine_onset_frame(
    samples: &[f32],
    approx_start: usize,
    hop_size: usize,
    fft_size: usize,
) -> usize {
    if samples.is_empty() {
        return 0;
    }
    let search_lo = approx_start.saturating_sub(hop_size);
    let search_hi = approx_start.saturating_add(fft_size).min(samples.len());
    if search_lo >= search_hi {
        return approx_start.min(samples.len() - 1);
    }

    let mut local_peak = 0.0_f32;
    for &raw in &samples[search_lo..search_hi] {
        let v = sanitize_f32(raw).abs();
        if v > local_peak {
            local_peak = v;
        }
    }
    if local_peak <= SILENCE_FLOOR_LINEAR {
        return approx_start.min(samples.len() - 1);
    }

    let onset_threshold = local_peak * 0.18;
    for (offset, &raw) in samples[search_lo..search_hi].iter().enumerate() {
        if sanitize_f32(raw).abs() >= onset_threshold {
            return search_lo + offset;
        }
    }
    approx_start.min(samples.len() - 1)
}

fn compute_detected_bar_count(sample_count: usize, cfg: &DrumSlicerConfig) -> u8 {
    if sample_count == 0 {
        return 0;
    }
    let bpm = f64::from(cfg.source_bpm_milli) * 0.001;
    let frames_per_beat = f64::from(cfg.sample_rate) * 60.0 / bpm;
    let frames_per_bar = (frames_per_beat * 4.0).max(1.0);
    let bars = ((sample_count as f64) / frames_per_bar).round();
    bars.clamp(1.0, 255.0) as u8
}

pub fn analyze_and_map_16_pads_in_workspace(
    ws: &mut DrumSlicerWorkspace,
    mono_samples: &[f32],
    cfg: &DrumSlicerConfig,
) -> DrumSliceAutoMapResult {
    let mut result = DrumSliceAutoMapResult::default();
    let total_frames = mono_samples.len();
    if total_frames == 0 {
        return result;
    }

    let s_cfg = cfg.sanitized();
    result.detected_bar_count = compute_detected_bar_count(total_frames, &s_cfg);

    let mut global_peak = 0.0_f32;
    for &raw in mono_samples {
        let v = sanitize_f32(raw).abs();
        if v > global_peak {
            global_peak = v;
        }
    }
    if global_peak < SILENCE_FLOOR_LINEAR {
        return result;
    }

    ws.clear_analysis_buffers();
    let fft_size = ws.fft_size;
    let base_hop = (fft_size / 4).max(16);
    let min_hop_for_cap =
        total_frames.saturating_add(MAX_ANALYSIS_FRAMES - 2) / (MAX_ANALYSIS_FRAMES - 1);
    let hop_size = base_hop.max(min_hop_for_cap).max(1);
    let bins = fft_size / 2 + 1;
    let inv_fft = 1.0_f32 / (fft_size as f32);

    let mut num_frames = 0_usize;
    let mut prev_energy = 0.0_f32;
    let mut max_e_diff = 0.0_f32;
    let mut max_flux = 0.0_f32;
    let mut cursor = 0_usize;

    while cursor < total_frames && num_frames < MAX_ANALYSIS_FRAMES {
        let mut energy_sum = 0.0_f64;
        for i in 0..fft_size {
            let sample = if cursor + i < total_frames {
                sanitize_f32(mono_samples[cursor + i])
            } else {
                0.0
            };
            energy_sum += f64::from(sample) * f64::from(sample);
            ws.fft_real[i] = sample * ws.hann_window[i];
            ws.fft_imag[i] = 0.0;
        }
        let rms = (energy_sum * f64::from(inv_fft)).sqrt() as f32;
        let e_diff = (rms - prev_energy).max(0.0);
        prev_energy = rms;

        fft_radix2_magnitudes(
            &mut ws.fft_real,
            &mut ws.fft_imag,
            &mut ws.curr_mag,
            &ws.twiddle_cos,
            &ws.twiddle_sin,
            fft_size,
        );

        let mut flux = 0.0_f32;
        for k in 0..bins {
            let diff = ws.curr_mag[k] - ws.prev_mag[k];
            if diff > 0.0 {
                flux += diff;
            }
            ws.prev_mag[k] = ws.curr_mag[k];
        }
        flux *= inv_fft;

        ws.energy_diff[num_frames] = e_diff;
        ws.spectral_flux[num_frames] = flux;
        ws.onset_frames[num_frames] = cursor;

        if e_diff > max_e_diff {
            max_e_diff = e_diff;
        }
        if flux > max_flux {
            max_flux = flux;
        }

        num_frames += 1;
        cursor = cursor.saturating_add(hop_size);
    }

    if num_frames == 0 {
        return result;
    }

    let flux_w = s_cfg.flux_weight;
    let energy_w = 1.0 - flux_w;
    for i in 0..num_frames {
        let norm_e = if max_e_diff > 1e-9 {
            ws.energy_diff[i] / max_e_diff
        } else {
            0.0
        };
        let norm_f = if max_flux > 1e-9 {
            ws.spectral_flux[i] / max_flux
        } else {
            0.0
        };
        ws.onset_curve[i] = sanitize_f32(energy_w * norm_e + flux_w * norm_f);
    }

    let mean_radius = 6_usize;
    let sens = s_cfg.sensitivity;
    let thresh_mult = 1.05 + (1.0 - sens) * 1.45;
    let thresh_bias = 0.03 + (1.0 - sens) * 0.22;
    let min_slice_frames = ((f64::from(s_cfg.min_slice_ms) * 0.001 * f64::from(s_cfg.sample_rate))
        .round() as usize)
        .max(1);

    let mut cand_count = 0_usize;
    for i in 0..num_frames {
        let val = ws.onset_curve[i];
        let is_local_max = if num_frames == 1 {
            true
        } else if i == 0 {
            val >= ws.onset_curve[1]
        } else if i + 1 == num_frames {
            val > ws.onset_curve[i - 1]
        } else {
            val >= ws.onset_curve[i - 1] && val > ws.onset_curve[i + 1]
        };
        if !is_local_max {
            continue;
        }

        let win_lo = i.saturating_sub(mean_radius);
        let win_hi = (i + mean_radius + 1).min(num_frames);
        let mut mean_sum = 0.0_f32;
        for &curve_val in &ws.onset_curve[win_lo..win_hi] {
            mean_sum += curve_val;
        }
        let local_mean = mean_sum / ((win_hi - win_lo).max(1) as f32);
        let threshold = local_mean * thresh_mult + thresh_bias;

        if val < threshold {
            continue;
        }

        let refined = refine_onset_frame(mono_samples, ws.onset_frames[i], hop_size, fft_size);
        if cand_count > 0 {
            let prev_idx = cand_count - 1;
            let prev_frame = ws.candidate_frames[prev_idx];
            if refined.saturating_sub(prev_frame) < min_slice_frames {
                if val > ws.candidate_strengths[prev_idx] {
                    ws.candidate_frames[prev_idx] = refined;
                    ws.candidate_strengths[prev_idx] = val;
                }
                continue;
            }
        }
        if cand_count < MAX_ANALYSIS_FRAMES {
            ws.candidate_frames[cand_count] = refined;
            ws.candidate_strengths[cand_count] = val;
            cand_count += 1;
        }
    }

    if cand_count == 0 {
        ws.candidate_frames[0] = 0;
        ws.candidate_strengths[0] = global_peak.min(1.0);
        cand_count = 1;
    }

    let max_slices = usize::from(s_cfg.max_slices).min(MAX_SLICES);
    let mut selected_frames = [0_usize; MAX_SLICES];
    let mut selected_strengths = [0.0_f32; MAX_SLICES];
    let selected_count = cand_count.min(max_slices);

    if cand_count <= max_slices {
        selected_frames[..selected_count].copy_from_slice(&ws.candidate_frames[..selected_count]);
        selected_strengths[..selected_count]
            .copy_from_slice(&ws.candidate_strengths[..selected_count]);
    } else {
        let mut used = [false; MAX_ANALYSIS_FRAMES];
        for slot in 0..selected_count {
            let mut best_idx = 0_usize;
            let mut best_val = -1.0_f32;
            for c in 0..cand_count {
                if used[c] {
                    continue;
                }
                let s = ws.candidate_strengths[c];
                if s > best_val
                    || ((s - best_val).abs() <= 1e-9
                        && ws.candidate_frames[c] < ws.candidate_frames[best_idx])
                {
                    best_val = s;
                    best_idx = c;
                }
            }
            used[best_idx] = true;
            selected_frames[slot] = ws.candidate_frames[best_idx];
            selected_strengths[slot] = ws.candidate_strengths[best_idx];
        }
        for i in 1..selected_count {
            let key_f = selected_frames[i];
            let key_s = selected_strengths[i];
            let mut j = i;
            while j > 0 && selected_frames[j - 1] > key_f {
                selected_frames[j] = selected_frames[j - 1];
                selected_strengths[j] = selected_strengths[j - 1];
                j -= 1;
            }
            selected_frames[j] = key_f;
            selected_strengths[j] = key_s;
        }
    }

    let zc_radius = (f64::from(s_cfg.zero_cross_window_ms) * 0.001 * f64::from(s_cfg.sample_rate))
        .round() as usize;
    let mut final_count = 0_usize;
    for i in 0..selected_count {
        let snapped = snap_to_zero_crossing(mono_samples, selected_frames[i], zc_radius);
        if final_count > 0 && snapped <= result.slices[final_count - 1].start_frame {
            continue;
        }
        result.slices[final_count] = DetectedDrumSlice {
            index: final_count as u8,
            start_frame: snapped,
            end_frame: total_frames,
            transient_strength: selected_strengths[i].clamp(0.0, 1.0),
            peak_linear: 0.0,
            assigned_pad: final_count as u8,
            assigned_midi_pitch: DEFAULT_BASE_MIDI_PITCH.saturating_add(final_count as u8),
        };
        final_count += 1;
    }

    for i in 0..final_count {
        let end = if i + 1 < final_count {
            result.slices[i + 1].start_frame
        } else {
            total_frames
        };
        result.slices[i].end_frame = end;
        let start = result.slices[i].start_frame.min(end);
        let mut peak = 0.0_f32;
        for &raw in &mono_samples[start..end] {
            let v = sanitize_f32(raw).abs();
            if v > peak {
                peak = v;
            }
        }
        result.slices[i].peak_linear = peak;
    }

    result.slice_count = final_count as u8;
    result
}
