use std::f64::consts::PI;

use super::{SpatialIrSynthError, SynthesizedIrBuffer};

const SILENCE_THRESHOLD: f32 = 1.584_893e-5;

pub fn shape_and_trim_ir(
    raw: &SynthesizedIrBuffer,
    fade_in_ms: f64,
    fade_out_ms: f64,
    max_duration_ms: f64,
) -> Result<SynthesizedIrBuffer, SpatialIrSynthError> {
    if !(8_000..=384_000).contains(&raw.sample_rate) {
        return Err(SpatialIrSynthError::InvalidSampleRate(raw.sample_rate));
    }
    if raw.frame_count == 0
        || raw.left.len() != raw.frame_count
        || raw.right.len() != raw.frame_count
    {
        return Err(SpatialIrSynthError::InvalidIrBuffer(
            "mismatched or empty stereo channel buffers",
        ));
    }
    if !fade_in_ms.is_finite() || fade_in_ms < 0.0 {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "fade_in_ms",
            value: fade_in_ms,
        });
    }
    if !fade_out_ms.is_finite() || fade_out_ms < 0.0 {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "fade_out_ms",
            value: fade_out_ms,
        });
    }
    if !max_duration_ms.is_finite() || max_duration_ms <= 0.0 {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "max_duration_ms",
            value: max_duration_ms,
        });
    }

    let fs = f64::from(raw.sample_rate);
    let max_frames = ((max_duration_ms / 1000.0) * fs).round().max(1.0) as usize;
    let capped_len = raw.frame_count.min(max_frames);

    let mut head_trim = 0usize;
    let head_limit = raw.direct_delay_frames.min(capped_len.saturating_sub(1));
    while head_trim < head_limit {
        let l = raw.left[head_trim];
        let r = raw.right[head_trim];
        if (l.is_finite() && l.abs() >= SILENCE_THRESHOLD)
            || (r.is_finite() && r.abs() >= SILENCE_THRESHOLD)
        {
            break;
        }
        head_trim += 1;
    }

    let mut tail_end = capped_len;
    let min_tail_end = (head_trim + 1).max(raw.direct_delay_frames.min(capped_len));
    while tail_end > min_tail_end {
        let idx = tail_end - 1;
        let l = raw.left[idx];
        let r = raw.right[idx];
        if (l.is_finite() && l.abs() >= SILENCE_THRESHOLD)
            || (r.is_finite() && r.abs() >= SILENCE_THRESHOLD)
        {
            break;
        }
        tail_end -= 1;
    }

    let new_len = tail_end.saturating_sub(head_trim).max(1);
    let mut left = Vec::with_capacity(new_len);
    let mut right = Vec::with_capacity(new_len);
    for i in 0..new_len {
        let src_idx = head_trim + i;
        let l = raw.left[src_idx];
        let r = raw.right[src_idx];
        left.push(if l.is_finite() { l } else { 0.0 });
        right.push(if r.is_finite() { r } else { 0.0 });
    }

    let fade_in_frames = (((fade_in_ms / 1000.0) * fs).round() as usize).min(new_len);
    if fade_in_frames > 0 {
        let denom = fade_in_frames as f64;
        for i in 0..fade_in_frames {
            let phase = PI * ((i as f64) / denom);
            let gain = (0.5 * (1.0 - phase.cos())) as f32;
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    let fade_out_frames = (((fade_out_ms / 1000.0) * fs).round() as usize).min(new_len);
    if fade_out_frames > 0 {
        let start = new_len - fade_out_frames;
        let denom = fade_out_frames as f64;
        for j in 0..fade_out_frames {
            let phase = PI * (((j + 1) as f64) / denom);
            let gain = (0.5 * (1.0 + phase.cos())) as f32;
            left[start + j] *= gain;
            right[start + j] *= gain;
        }
    }

    let mut energy_sum = 0.0_f64;
    let mut peak = 0.0_f64;
    for i in 0..new_len {
        let l = f64::from(left[i]);
        let r = f64::from(right[i]);
        energy_sum += 0.5 * (l * l + r * r);
        peak = peak.max(l.abs()).max(r.abs());
    }
    let rms_energy = energy_sum.sqrt();
    let norm_denom = rms_energy.max(peak);
    if norm_denom > 1e-12 && norm_denom.is_finite() {
        let inv = (1.0 / norm_denom) as f32;
        for i in 0..new_len {
            left[i] *= inv;
            right[i] *= inv;
        }
    }

    let head_trim_ms = (head_trim as f64 / fs) * 1000.0;
    let new_duration_ms = (new_len as f64 / fs) * 1000.0;
    let mut rays = Vec::with_capacity(raw.rays.len());
    for ray in &raw.rays {
        let shifted = (ray.delay_ms - head_trim_ms).max(0.0);
        if shifted <= new_duration_ms + 0.5 {
            let mut updated = ray.clone();
            updated.delay_ms = shifted;
            rays.push(updated);
        }
    }

    Ok(SynthesizedIrBuffer {
        sample_rate: raw.sample_rate,
        frame_count: new_len,
        left,
        right,
        direct_delay_frames: raw.direct_delay_frames.saturating_sub(head_trim),
        rays,
    })
}
