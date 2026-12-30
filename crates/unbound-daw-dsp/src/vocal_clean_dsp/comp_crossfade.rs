use crate::smoother::flush_denormal;
use crate::vocal_clean_dsp::de_breath::sanitize_sample;
use std::f64::consts::FRAC_PI_2;

pub const DEFAULT_CROSSFADE_MS: f32 = 10.0;
pub const MIN_CROSSFADE_MS: f32 = 2.0;
pub const MAX_CROSSFADE_MS: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompCrossfadeSlice {
    pub take_index: usize,
    pub start_frame: u64,
    pub end_frame: u64,
    pub fade_in_frames: u32,
    pub fade_out_frames: u32,
}

#[inline]
pub fn equal_power_fade_in(pos: u64, fade_frames: u32) -> f64 {
    if fade_frames == 0 {
        return 1.0;
    }
    if fade_frames == 1 {
        return FRAC_PI_2.sin() * 0.5_f64.sqrt();
    }
    let denom = f64::from(fade_frames - 1);
    let u = (pos as f64 / denom).clamp(0.0, 1.0);
    (FRAC_PI_2 * u).sin()
}

#[inline]
pub fn equal_power_fade_out(pos: u64, fade_frames: u32) -> f64 {
    if fade_frames == 0 {
        return 1.0;
    }
    if fade_frames == 1 {
        return FRAC_PI_2.sin() * 0.5_f64.sqrt();
    }
    let denom = f64::from(fade_frames - 1);
    let u = (pos as f64 / denom).clamp(0.0, 1.0);
    (FRAC_PI_2 * u).cos()
}

#[inline]
pub fn evaluate_slice_gain(slice: &CompCrossfadeSlice, frame: u64) -> f64 {
    if frame < slice.start_frame || frame >= slice.end_frame || slice.end_frame <= slice.start_frame
    {
        return 0.0;
    }
    let slice_len = slice.end_frame - slice.start_frame;
    let fade_in = u64::from(slice.fade_in_frames).min(slice_len);
    let fade_out = u64::from(slice.fade_out_frames).min(slice_len);

    let mut gain = 1.0;
    if fade_in > 0 {
        let offset_in = frame - slice.start_frame;
        if offset_in < fade_in {
            gain *= equal_power_fade_in(offset_in, fade_in as u32);
        }
    }
    if fade_out > 0 {
        let fade_out_start = slice.end_frame - fade_out;
        if frame >= fade_out_start {
            let offset_out = frame - fade_out_start;
            gain *= equal_power_fade_out(offset_out, fade_out as u32);
        }
    }
    gain
}

pub fn crossfade_frames_for_ms(sample_rate: u32, crossfade_ms: f32) -> u32 {
    let sr = sample_rate.max(1);
    let clamped_ms = if crossfade_ms.is_finite() {
        crossfade_ms.clamp(MIN_CROSSFADE_MS, MAX_CROSSFADE_MS)
    } else {
        DEFAULT_CROSSFADE_MS
    };
    ((f64::from(sr) * f64::from(clamped_ms) * 0.001).round() as u32).max(2)
}

pub fn build_symmetric_crossfade_slices(
    regions: &[(usize, u64, u64)],
    crossfade_frames: u32,
) -> Vec<CompCrossfadeSlice> {
    if regions.is_empty() {
        return Vec::new();
    }
    let mut slices = Vec::with_capacity(regions.len());
    for &(take_index, start_frame, end_frame) in regions {
        if end_frame <= start_frame {
            continue;
        }
        slices.push(CompCrossfadeSlice {
            take_index,
            start_frame,
            end_frame,
            fade_in_frames: 0,
            fade_out_frames: 0,
        });
    }
    if slices.len() < 2 || crossfade_frames < 2 {
        return slices;
    }

    let half_left = u64::from(crossfade_frames / 2);
    let half_right = u64::from(crossfade_frames) - half_left;
    for idx in 0..(slices.len() - 1) {
        let left_len = slices[idx]
            .end_frame
            .saturating_sub(slices[idx].start_frame);
        let right_len = slices[idx + 1]
            .end_frame
            .saturating_sub(slices[idx + 1].start_frame);
        if slices[idx].end_frame != slices[idx + 1].start_frame {
            continue;
        }
        let max_left_extend = right_len / 2;
        let max_right_extend = left_len / 2;
        let ext_right = half_right.min(max_left_extend);
        let ext_left = half_left.min(max_right_extend);
        let overlap = ext_left + ext_right;
        if overlap < 2 {
            continue;
        }
        let overlap_u32 = overlap.min(u64::from(u32::MAX)) as u32;
        slices[idx].end_frame = slices[idx].end_frame.saturating_add(ext_right);
        slices[idx].fade_out_frames = overlap_u32;
        slices[idx + 1].start_frame = slices[idx + 1].start_frame.saturating_sub(ext_left);
        slices[idx + 1].fade_in_frames = overlap_u32;
    }
    slices
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuickSwipeCrossfadeRenderer;

impl QuickSwipeCrossfadeRenderer {
    pub const fn new() -> Self {
        Self
    }

    pub fn render_block(
        &self,
        take_buffers: &[&[f32]],
        slices: &[CompCrossfadeSlice],
        start_frame: u64,
        output: &mut [f32],
    ) {
        for (idx, out_sample) in output.iter_mut().enumerate() {
            let frame = start_frame.saturating_add(idx as u64);
            let mut acc = 0.0_f64;
            for slice in slices {
                if frame < slice.start_frame || frame >= slice.end_frame {
                    continue;
                }
                let sample = take_buffers
                    .get(slice.take_index)
                    .and_then(|buf| usize::try_from(frame).ok().and_then(|f| buf.get(f)))
                    .copied()
                    .map(sanitize_sample)
                    .unwrap_or(0.0);
                let gain = evaluate_slice_gain(slice, frame);
                acc += f64::from(sample) * gain;
            }
            *out_sample = flush_denormal(acc) as f32;
        }
    }

    pub fn render_offline(
        &self,
        take_buffers: &[&[f32]],
        slices: &[CompCrossfadeSlice],
        output: &mut [f32],
    ) {
        self.render_block(take_buffers, slices, 0, output);
    }
}
