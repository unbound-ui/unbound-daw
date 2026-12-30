use crate::vocal_align_dsp::mel_envelope::MelEnvelopeFeatures;

pub fn detect_transients(
    guide: &MelEnvelopeFeatures,
    sample_rate: u32,
    hop_frames: usize,
    transient_protect_ms: f32,
) -> Vec<bool> {
    let n = guide.num_hops;
    if n == 0 {
        return Vec::new();
    }
    let protect_hops =
        (((transient_protect_ms.clamp(0.0, 60.0) as f64) * 0.001 * (sample_rate.max(8000) as f64))
            / (hop_frames.max(1) as f64))
            .round() as usize;
    if protect_hops == 0 {
        return vec![false; n];
    }

    let mut global_hf_flux_sum = 0.0_f64;
    let mut active_count = 0_usize;
    for i in 0..n {
        if guide.active_flags[i] {
            global_hf_flux_sum += guide.hf_flux[i] as f64;
            active_count += 1;
        }
    }
    if active_count == 0 {
        return vec![false; n];
    }
    let mean_hf_flux = (global_hf_flux_sum / active_count as f64) as f32;
    let mut flags = vec![false; n];
    let lookback = 6_usize;
    let cooldown = (protect_hops / 2).max(2);
    let mut last_onset: Option<usize> = None;

    for i in 0..n {
        if !guide.active_flags[i] || guide.frame_rms[i] < 0.005 {
            continue;
        }
        let start = i.saturating_sub(lookback);
        let mut local_flux = 0.0_f32;
        let mut local_rms = 0.0_f32;
        let count = i.saturating_sub(start).max(1) as f32;
        for k in start..i {
            local_flux += guide.hf_flux[k];
            local_rms += guide.frame_rms[k];
        }
        local_flux /= count;
        local_rms /= count;

        let cur_flux = guide.hf_flux[i];
        let cur_rms = guide.frame_rms[i];
        let cur_hf_ratio = if cur_rms > 1e-6 {
            guide.hf_energy[i].sqrt() / (cur_rms + 1e-6)
        } else {
            0.0
        };

        let hf_spike = cur_flux > (local_flux * 2.4).max(mean_hf_flux * 1.8) && cur_flux > 1e-3;
        let energy_jump = cur_rms > (local_rms * 2.8).max(0.01) && cur_hf_ratio > 0.15;

        if hf_spike || energy_jump {
            let can_trigger = match last_onset {
                Some(prev) => i.saturating_sub(prev) >= cooldown,
                None => true,
            };
            if can_trigger {
                last_onset = Some(i);
                let end = (i + protect_hops).min(n);
                for slot in &mut flags[i..end] {
                    *slot = true;
                }
            }
        }
    }

    flags
}

pub fn apply_transient_protection(
    guide_to_dub_frames: &mut [f64],
    transient_flags: &[bool],
    hop_frames: usize,
    dub_total_samples: usize,
) {
    let n = guide_to_dub_frames.len().min(transient_flags.len());
    if n <= 1 || hop_frames == 0 {
        return;
    }
    let hop_f = hop_frames as f64;
    let max_dub = dub_total_samples.saturating_sub(1) as f64;

    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if transient_flags[i] {
            let start = i;
            while i < n && transient_flags[i] {
                i += 1;
            }
            runs.push((start, i - 1));
        } else {
            i += 1;
        }
    }
    if runs.is_empty() {
        return;
    }

    let original = guide_to_dub_frames.to_vec();
    let mut locked_runs: Vec<(usize, usize, f64)> = Vec::with_capacity(runs.len());
    let mut min_allowed_start = 0.0_f64;

    for (start, end) in runs {
        let len_hops = end - start;
        let run_span = (len_hops as f64) * hop_f;
        let anchor_idx = start;
        let desired_start = original[anchor_idx];
        let max_start = (max_dub - run_span).max(0.0);
        let locked_start = desired_start.clamp(min_allowed_start, max_start);
        for (offset, slot) in guide_to_dub_frames[start..=end].iter_mut().enumerate() {
            *slot = locked_start + (offset as f64) * hop_f;
        }
        locked_runs.push((start, end, locked_start));
        min_allowed_start = locked_start + run_span;
    }

    let first_start = locked_runs[0].0;
    if first_start > 0 {
        let target_end = guide_to_dub_frames[first_start];
        let orig_end = original[first_start];
        let delta = target_end - orig_end;
        for k in 0..first_start {
            let frac = k as f64 / first_start as f64;
            let blended = (original[k] + delta * frac).clamp(0.0, target_end);
            guide_to_dub_frames[k] = blended;
        }
        enforce_slice_monotone(&mut guide_to_dub_frames[..=first_start], 0.0, target_end);
    }

    for r in 0..locked_runs.len().saturating_sub(1) {
        let left_end = locked_runs[r].1;
        let right_start = locked_runs[r + 1].0;
        if right_start <= left_end + 1 {
            continue;
        }
        let left_val = guide_to_dub_frames[left_end];
        let right_val = guide_to_dub_frames[right_start];
        let orig_left = original[left_end];
        let orig_right = original[right_start];
        let orig_span = orig_right - orig_left;
        let new_span = (right_val - left_val).max(0.0);
        let hop_span = (right_start - left_end) as f64;

        for k in (left_end + 1)..right_start {
            let v = if orig_span > 1e-6 {
                let norm = ((original[k] - orig_left) / orig_span).clamp(0.0, 1.0);
                left_val + norm * new_span
            } else {
                let norm = (k - left_end) as f64 / hop_span;
                left_val + norm * new_span
            };
            guide_to_dub_frames[k] = v.clamp(left_val, right_val);
        }
        enforce_slice_monotone(
            &mut guide_to_dub_frames[left_end..=right_start],
            left_val,
            right_val,
        );
    }

    if let Some(&(_, last_end, _)) = locked_runs.last()
        && last_end + 1 < n
    {
        let left_val = guide_to_dub_frames[last_end];
        let orig_left = original[last_end];
        let delta = left_val - orig_left;
        let tail_len = (n - 1 - last_end).max(1) as f64;
        for k in (last_end + 1)..n {
            let decay = 1.0 - ((k - last_end) as f64 / tail_len);
            let v = (original[k] + delta * decay).clamp(left_val, max_dub);
            guide_to_dub_frames[k] = v;
        }
        enforce_slice_monotone(&mut guide_to_dub_frames[last_end..n], left_val, max_dub);
    }
}

fn enforce_slice_monotone(slice: &mut [f64], min_val: f64, max_val: f64) {
    let mut prev = min_val;
    for slot in slice.iter_mut() {
        let clamped = slot.clamp(prev, max_val);
        *slot = clamped;
        prev = clamped;
    }
}
