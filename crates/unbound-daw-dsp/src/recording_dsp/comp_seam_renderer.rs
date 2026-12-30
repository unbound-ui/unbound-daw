use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompSeamCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompSeamSegment {
    pub start_frame: usize,
    pub end_frame: usize,
    pub take_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompSeamFade {
    pub seam_start: usize,
    pub seam_end: usize,
    pub outgoing_take: usize,
    pub incoming_take: usize,
    pub curve: CompSeamCurve,
}

#[must_use]
pub fn evaluate_seam_gains(curve: CompSeamCurve, t: f64) -> (f32, f32) {
    let clamped = t.clamp(0.0, 1.0);
    let (out_g, in_g) = match curve {
        CompSeamCurve::EqualPower => {
            let angle = clamped * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CompSeamCurve::Linear => (1.0 - clamped, clamped),
        CompSeamCurve::SCurve => {
            let smooth = clamped * clamped * (3.0 - 2.0 * clamped);
            (1.0 - smooth, smooth)
        }
        CompSeamCurve::Logarithmic => {
            let k = 3.0_f64;
            let denom = k.exp_m1();
            let in_curve = ((k * clamped).exp_m1()) / denom;
            let out_curve = ((k * (1.0 - clamped)).exp_m1()) / denom;
            (out_curve, in_curve)
        }
    };
    (out_g as f32, in_g as f32)
}

#[must_use]
pub fn find_zero_crossing_offset(
    left_a: &[f32],
    right_a: &[f32],
    left_b: &[f32],
    right_b: &[f32],
    center_frame: usize,
    search_radius_frames: usize,
) -> isize {
    let min_len = left_a
        .len()
        .min(right_a.len())
        .min(left_b.len())
        .min(right_b.len());
    if min_len < 2 || center_frame >= min_len {
        return 0;
    }
    let start = center_frame.saturating_sub(search_radius_frames).max(1);
    let end = center_frame
        .saturating_add(search_radius_frames)
        .min(min_len - 1);

    let mut best_offset: isize = 0;
    let mut best_score = f64::INFINITY;

    for frame in start..=end {
        let a_prev = 0.5 * (f64::from(left_a[frame - 1]) + f64::from(right_a[frame - 1]));
        let a_curr = 0.5 * (f64::from(left_a[frame]) + f64::from(right_a[frame]));
        let b_prev = 0.5 * (f64::from(left_b[frame - 1]) + f64::from(right_b[frame - 1]));
        let b_curr = 0.5 * (f64::from(left_b[frame]) + f64::from(right_b[frame]));

        let a_zero = (a_prev <= 0.0 && a_curr >= 0.0) || (a_prev >= 0.0 && a_curr <= 0.0);
        let b_zero = (b_prev <= 0.0 && b_curr >= 0.0) || (b_prev >= 0.0 && b_curr <= 0.0);
        let same_slope = (a_curr - a_prev) * (b_curr - b_prev) >= 0.0;

        let energy_penalty = a_curr.abs() + b_curr.abs() + (a_curr - b_curr).abs();
        let zero_bonus = if a_zero && b_zero && same_slope {
            0.0
        } else if a_zero || b_zero {
            0.25
        } else {
            1.0
        };
        let dist_penalty = ((frame as isize - center_frame as isize).unsigned_abs() as f64) * 1e-4;
        let score = energy_penalty + zero_bonus + dist_penalty;
        if score < best_score {
            best_score = score;
            best_offset = frame as isize - center_frame as isize;
        }
    }

    best_offset
}

#[derive(Debug, Clone, Default)]
pub struct CompSeamRenderer {
    segments: Vec<CompSeamSegment>,
    fades: Vec<CompSeamFade>,
}

impl CompSeamRenderer {
    #[must_use]
    pub fn new(mut segments: Vec<CompSeamSegment>, mut fades: Vec<CompSeamFade>) -> Self {
        segments.retain(|s| s.start_frame < s.end_frame);
        segments.sort_by_key(|s| (s.start_frame, s.end_frame));
        fades.retain(|f| f.seam_start < f.seam_end);
        fades.sort_by_key(|f| (f.seam_start, f.seam_end));
        Self { segments, fades }
    }

    #[must_use]
    pub fn segments(&self) -> &[CompSeamSegment] {
        &self.segments
    }

    #[must_use]
    pub fn fades(&self) -> &[CompSeamFade] {
        &self.fades
    }

    #[must_use]
    fn find_fade_at(&self, frame: usize) -> Option<&CompSeamFade> {
        let idx = self.fades.partition_point(|f| f.seam_end <= frame);
        self.fades
            .get(idx)
            .filter(|f| frame >= f.seam_start && frame < f.seam_end)
    }

    #[must_use]
    fn find_segment_at(&self, frame: usize) -> Option<&CompSeamSegment> {
        let idx = self.segments.partition_point(|s| s.end_frame <= frame);
        self.segments
            .get(idx)
            .filter(|s| frame >= s.start_frame && frame < s.end_frame)
    }

    pub fn render_block(
        &self,
        start_frame: usize,
        takes_l: &[&[f32]],
        takes_r: &[&[f32]],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let len = out_l.len().min(out_r.len());
        for i in 0..len {
            let frame = start_frame.saturating_add(i);
            if let Some(fade) = self.find_fade_at(frame) {
                let span = fade.seam_end.saturating_sub(fade.seam_start).max(1);
                let t = ((frame - fade.seam_start) as f64) / (span as f64);
                let (g_out, g_in) = evaluate_seam_gains(fade.curve, t);
                let out_sample_l = sample_at(takes_l, fade.outgoing_take, frame);
                let out_sample_r = sample_at(takes_r, fade.outgoing_take, frame);
                let in_sample_l = sample_at(takes_l, fade.incoming_take, frame);
                let in_sample_r = sample_at(takes_r, fade.incoming_take, frame);
                out_l[i] = sanitize_sample(out_sample_l * g_out + in_sample_l * g_in);
                out_r[i] = sanitize_sample(out_sample_r * g_out + in_sample_r * g_in);
            } else if let Some(seg) = self.find_segment_at(frame) {
                out_l[i] = sanitize_sample(sample_at(takes_l, seg.take_index, frame));
                out_r[i] = sanitize_sample(sample_at(takes_r, seg.take_index, frame));
            } else {
                out_l[i] = 0.0;
                out_r[i] = 0.0;
            }
        }
    }
}

#[inline]
fn sample_at(takes: &[&[f32]], take_index: usize, frame: usize) -> f32 {
    takes
        .get(take_index)
        .and_then(|buf| buf.get(frame).copied())
        .unwrap_or(0.0)
}

#[inline]
fn sanitize_sample(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}
