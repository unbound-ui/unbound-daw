use crate::drum_slicer_dsp::detector::DrumSlicerWorkspace;
use crate::drum_slicer_dsp::fft::fill_periodic_hann_window;
use crate::drum_slicer_dsp::types::{
    DetectedDrumSlice, DrumSliceAutoMapResult, DrumSlicerConfig, ExportedSliceMidiEvent,
    MAX_EXPORTED_MIDI_EVENTS, MAX_SLICES, MAX_STRETCH_RATIO, MAX_WSOLA_WINDOW, MIN_STRETCH_RATIO,
    sanitize_f32,
};
use std::f64::consts::PI;

pub fn render_resynced_slice_in_workspace(
    ws: &mut DrumSlicerWorkspace,
    source_samples: &[f32],
    slice: &DetectedDrumSlice,
    stretch_ratio: f32,
    out_mono: &mut [f32],
) -> usize {
    if source_samples.is_empty() || out_mono.is_empty() {
        return 0;
    }
    if slice.start_frame >= source_samples.len() || slice.end_frame <= slice.start_frame {
        return 0;
    }
    let end = slice.end_frame.min(source_samples.len());
    let src = &source_samples[slice.start_frame..end];
    let src_len = src.len();
    if src_len == 0 {
        return 0;
    }

    let ratio = if stretch_ratio.is_finite() {
        stretch_ratio.clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO)
    } else {
        1.0
    };

    let target_len = ((src_len as f64) * f64::from(ratio)).round().max(1.0) as usize;
    let render_len = target_len.min(out_mono.len());
    out_mono[..render_len].fill(0.0);

    let mut max_src_peak = 0.0_f32;
    for &raw in src {
        let a = sanitize_f32(raw).abs();
        if a > max_src_peak {
            max_src_peak = a;
        }
    }
    let amplitude_bound = (max_src_peak * 1.25).max(1.0);

    if (ratio - 1.0).abs() < 1e-4 {
        let copy_len = render_len.min(src_len);
        for i in 0..copy_len {
            out_mono[i] = sanitize_f32(src[i]).clamp(-amplitude_bound, amplitude_bound);
        }
        apply_tail_fade_out(&mut out_mono[..render_len]);
        return render_len;
    }

    if src_len < 32 {
        render_linear_fallback(src, &mut out_mono[..render_len], amplitude_bound);
        apply_tail_fade_out(&mut out_mono[..render_len]);
        return render_len;
    }

    let desired_win = 512_usize.min(MAX_WSOLA_WINDOW).min(src_len);
    let win_len = (desired_win & !1).max(16);
    let half_win = win_len / 2;
    fill_periodic_hann_window(&mut ws.wsola_window, win_len);

    let first_limit = win_len.min(render_len);
    for k in 0..first_limit {
        let sample = sanitize_f32(src[k]);
        let gain = if k < half_win {
            1.0_f32
        } else {
            ws.wsola_window[k]
        };
        out_mono[k] = sanitize_f32(sample * gain);
    }

    let max_src_start = src_len.saturating_sub(win_len);
    let search_radius = (half_win / 2).max(8);
    let mut prev_src_pos = 0_usize;
    let mut out_pos = half_win;

    while out_pos < render_len {
        let nominal_src =
            (((out_pos as f64) / f64::from(ratio)).round() as usize).min(max_src_start);
        let natural_ref = prev_src_pos.saturating_add(half_win);
        let best_src_pos = if natural_ref + half_win <= src_len {
            find_best_wsola_offset(
                src,
                natural_ref,
                nominal_src,
                max_src_start,
                half_win,
                search_radius,
            )
        } else {
            nominal_src
        };

        let grain_limit = win_len.min(render_len - out_pos);
        for k in 0..grain_limit {
            let s_idx = best_src_pos + k;
            let sample = if s_idx < src_len {
                sanitize_f32(src[s_idx])
            } else {
                0.0
            };
            let weighted = sample * ws.wsola_window[k];
            out_mono[out_pos + k] = sanitize_f32(out_mono[out_pos + k] + weighted);
        }

        prev_src_pos = best_src_pos;
        out_pos = out_pos.saturating_add(half_win);
    }

    apply_tail_fade_out(&mut out_mono[..render_len]);
    for sample in &mut out_mono[..render_len] {
        *sample = sanitize_f32(*sample).clamp(-amplitude_bound, amplitude_bound);
    }

    render_len
}

fn find_best_wsola_offset(
    src: &[f32],
    natural_ref: usize,
    nominal_src: usize,
    max_src_start: usize,
    compare_len: usize,
    search_radius: usize,
) -> usize {
    let lo = nominal_src.saturating_sub(search_radius);
    let hi = nominal_src.saturating_add(search_radius).min(max_src_start);
    if lo >= hi {
        return nominal_src.min(max_src_start);
    }

    let stride = if compare_len >= 128 { 2 } else { 1 };
    let mut best_pos = nominal_src.min(max_src_start);
    let mut best_score = f64::NEG_INFINITY;

    for cand in lo..=hi {
        let mut dot = 0.0_f64;
        let mut norm_a = 1e-12_f64;
        let mut norm_b = 1e-12_f64;
        let mut k = 0_usize;
        while k < compare_len {
            let a = f64::from(sanitize_f32(src[natural_ref + k]));
            let b = f64::from(sanitize_f32(src[cand + k]));
            dot += a * b;
            norm_a += a * a;
            norm_b += b * b;
            k += stride;
        }
        let score = dot / (norm_a * norm_b).sqrt();
        if score > best_score
            || ((score - best_score).abs() <= 1e-12
                && cand.abs_diff(nominal_src) < best_pos.abs_diff(nominal_src))
        {
            best_score = score;
            best_pos = cand;
        }
    }

    best_pos
}

fn render_linear_fallback(src: &[f32], out: &mut [f32], amplitude_bound: f32) {
    let src_len = src.len();
    let out_len = out.len();
    if src_len == 0 || out_len == 0 {
        return;
    }
    let last_src = src_len - 1;
    let denom = (out_len.saturating_sub(1)).max(1) as f64;
    for (i, slot) in out.iter_mut().enumerate() {
        let pos = (i as f64) * (last_src as f64) / denom;
        let idx0 = (pos.floor() as usize).min(last_src);
        let idx1 = (idx0 + 1).min(last_src);
        let frac = (pos - (idx0 as f64)) as f32;
        let s0 = sanitize_f32(src[idx0]);
        let s1 = sanitize_f32(src[idx1]);
        *slot = sanitize_f32(s0 + (s1 - s0) * frac).clamp(-amplitude_bound, amplitude_bound);
    }
}

fn apply_tail_fade_out(buf: &mut [f32]) {
    let len = buf.len();
    if len < 4 {
        return;
    }
    let fade_len = 32_usize.min(len / 4).max(2);
    let start = len - fade_len;
    let denom = fade_len as f64;
    for i in 0..fade_len {
        let t = (i as f64 + 1.0) / denom;
        let gain = (0.5 * (1.0 + (PI * t).cos())) as f32;
        buf[start + i] = sanitize_f32(buf[start + i] * gain);
    }
}

pub fn export_midi_groove_events(
    result: &DrumSliceAutoMapResult,
    source_frames: usize,
    cfg: &DrumSlicerConfig,
    ppq: u32,
) -> ([ExportedSliceMidiEvent; MAX_EXPORTED_MIDI_EVENTS], usize) {
    let mut events = [ExportedSliceMidiEvent::default(); MAX_EXPORTED_MIDI_EVENTS];
    let slice_count = usize::from(result.slice_count).min(MAX_SLICES);
    if slice_count == 0 || source_frames == 0 || ppq == 0 {
        return (events, 0);
    }

    let s_cfg = cfg.sanitized();
    let stretch_ratio = f64::from(s_cfg.source_bpm_milli) / f64::from(s_cfg.target_bpm_milli);
    let resynced_secs = ((source_frames as f64) * stretch_ratio) / f64::from(s_cfg.sample_rate);
    let target_bpm = f64::from(s_cfg.target_bpm_milli) * 0.001;
    let total_beats = resynced_secs * (target_bpm / 60.0);
    let total_ticks = (total_beats * f64::from(ppq)).round().max(1.0) as i64;

    let mut out_count = 0_usize;
    let inv_source_frames = 1.0 / (source_frames as f64);

    for slice in result.slices.iter().take(slice_count) {
        if out_count >= MAX_EXPORTED_MIDI_EVENTS {
            break;
        }
        let start_frac = (slice.start_frame.min(source_frames) as f64) * inv_source_frames;
        let end_frac = (slice.end_frame.min(source_frames) as f64) * inv_source_frames;
        let start_tick = (start_frac * (total_ticks as f64)).round() as i64;
        let end_tick = (end_frac * (total_ticks as f64)).round() as i64;
        let duration_ticks = (end_tick - start_tick).max(1);
        let peak_clamped = sanitize_f32(slice.peak_linear).clamp(0.0, 1.0);
        let vel = ((peak_clamped * 126.0).round() as i32 + 1).clamp(1, 127) as u8;

        events[out_count] = ExportedSliceMidiEvent {
            tick: start_tick.max(0),
            duration_ticks,
            midi_pitch: slice.assigned_midi_pitch.min(127),
            velocity: vel,
            slice_index: slice.index,
        };
        out_count += 1;
    }

    (events, out_count)
}
