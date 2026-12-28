use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};
use unbound_daw_core::audio_clip::AudioFadeCurve;

use super::StretchError;

pub const DEFAULT_LOG_STEEPNESS: f64 = 9.0;
pub const MIN_LOG_STEEPNESS: f64 = 0.5;
pub const MAX_LOG_STEEPNESS: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeCurveKind {
    #[default]
    Linear,
    Logarithmic,
    EqualPower,
}

impl From<AudioFadeCurve> for FadeCurveKind {
    fn from(value: AudioFadeCurve) -> Self {
        match value {
            AudioFadeCurve::Linear => Self::Linear,
            AudioFadeCurve::EqualPower => Self::EqualPower,
            AudioFadeCurve::Exponential => Self::Logarithmic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeShapeConfig {
    pub fade_in_frames: usize,
    pub fade_out_frames: usize,
    pub in_curve: FadeCurveKind,
    pub out_curve: FadeCurveKind,
    pub log_steepness: f64,
}

impl FadeShapeConfig {
    pub fn new(
        fade_in_frames: usize,
        fade_out_frames: usize,
        in_curve: FadeCurveKind,
        out_curve: FadeCurveKind,
        log_steepness: f64,
    ) -> Result<Self, StretchError> {
        validate_log_steepness(log_steepness)?;
        Ok(Self {
            fade_in_frames,
            fade_out_frames,
            in_curve,
            out_curve,
            log_steepness,
        })
    }

    pub const fn symmetric(
        fade_in_frames: usize,
        fade_out_frames: usize,
        curve: FadeCurveKind,
    ) -> Self {
        Self {
            fade_in_frames,
            fade_out_frames,
            in_curve: curve,
            out_curve: curve,
            log_steepness: DEFAULT_LOG_STEEPNESS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeConfig {
    pub overlap_frames: usize,
    pub curve: FadeCurveKind,
    pub log_steepness: f64,
}

impl CrossfadeConfig {
    pub fn new(
        overlap_frames: usize,
        curve: FadeCurveKind,
        log_steepness: f64,
    ) -> Result<Self, StretchError> {
        validate_log_steepness(log_steepness)?;
        Ok(Self {
            overlap_frames,
            curve,
            log_steepness,
        })
    }

    pub const fn with_default_steepness(overlap_frames: usize, curve: FadeCurveKind) -> Self {
        Self {
            overlap_frames,
            curve,
            log_steepness: DEFAULT_LOG_STEEPNESS,
        }
    }
}

fn validate_log_steepness(value: f64) -> Result<(), StretchError> {
    if !value.is_finite() || !(MIN_LOG_STEEPNESS..=MAX_LOG_STEEPNESS).contains(&value) {
        return Err(StretchError::InvalidParameter {
            name: "log_steepness",
            value,
        });
    }
    Ok(())
}

fn clamp_log_steepness(value: f64) -> f64 {
    if !value.is_finite() {
        return DEFAULT_LOG_STEEPNESS;
    }
    value.clamp(MIN_LOG_STEEPNESS, MAX_LOG_STEEPNESS)
}

pub fn evaluate_curve_gain(progress: f64, curve: FadeCurveKind, log_steepness: f64) -> f64 {
    if !progress.is_finite() {
        return 0.0;
    }
    let t = progress.clamp(0.0, 1.0);
    match curve {
        FadeCurveKind::Linear => t,
        FadeCurveKind::EqualPower => (FRAC_PI_2 * t).sin(),
        FadeCurveKind::Logarithmic => {
            let k = clamp_log_steepness(log_steepness);
            (1.0 + k * t).ln() / (1.0 + k).ln()
        }
    }
}

pub fn evaluate_clip_envelope(
    frame_index: usize,
    total_frames: usize,
    config: &FadeShapeConfig,
) -> f64 {
    if total_frames == 0 || frame_index >= total_frames {
        return 0.0;
    }

    let in_gain = if config.fade_in_frames == 0 || frame_index >= config.fade_in_frames {
        1.0
    } else if config.fade_in_frames == 1 {
        0.0
    } else {
        let t = (frame_index as f64) / ((config.fade_in_frames - 1) as f64);
        evaluate_curve_gain(t, config.in_curve, config.log_steepness)
    };

    let fade_out_start = total_frames.saturating_sub(config.fade_out_frames);
    let out_gain = if config.fade_out_frames == 0 || frame_index < fade_out_start {
        1.0
    } else if config.fade_out_frames == 1 || frame_index + 1 >= total_frames {
        0.0
    } else {
        let rem = ((total_frames - 1 - frame_index) as f64) / ((config.fade_out_frames - 1) as f64);
        evaluate_curve_gain(rem, config.out_curve, config.log_steepness)
    };

    (in_gain * out_gain).clamp(0.0, 1.0)
}

pub fn apply_fade_envelope_in_place(
    left: &mut [f32],
    right: &mut [f32],
    clip_start_offset: usize,
    total_clip_frames: usize,
    config: &FadeShapeConfig,
) {
    let len = left.len().min(right.len());
    for i in 0..len {
        let abs_frame = clip_start_offset.saturating_add(i);
        let gain = evaluate_clip_envelope(abs_frame, total_clip_frames, config);
        let l = sanitize_sample(left[i]);
        let r = sanitize_sample(right[i]);
        left[i] = (l * gain) as f32;
        right[i] = (r * gain) as f32;
    }
}

pub fn evaluate_crossfade_gains(frame_index: usize, config: &CrossfadeConfig) -> (f64, f64) {
    if config.overlap_frames == 0 || frame_index >= config.overlap_frames {
        return (0.0, 1.0);
    }
    if config.overlap_frames == 1 {
        return (0.5, 0.5);
    }
    let t = (frame_index as f64) / ((config.overlap_frames - 1) as f64);
    let gain_in = evaluate_curve_gain(t, config.curve, config.log_steepness);
    let gain_out = evaluate_curve_gain(1.0 - t, config.curve, config.log_steepness);
    (gain_out, gain_in)
}

#[expect(clippy::too_many_arguments)]
pub fn render_crossfade_block(
    out_a_l: &[f32],
    out_a_r: &[f32],
    in_b_l: &[f32],
    in_b_r: &[f32],
    overlap_offset: usize,
    config: &CrossfadeConfig,
    dst_l: &mut [f32],
    dst_r: &mut [f32],
) -> usize {
    let len = dst_l
        .len()
        .min(dst_r.len())
        .min(out_a_l.len())
        .min(out_a_r.len())
        .min(in_b_l.len())
        .min(in_b_r.len());
    for i in 0..len {
        let frame_idx = overlap_offset.saturating_add(i);
        let (g_out, g_in) = evaluate_crossfade_gains(frame_idx, config);
        let a_l = sanitize_sample(out_a_l[i]);
        let a_r = sanitize_sample(out_a_r[i]);
        let b_l = sanitize_sample(in_b_l[i]);
        let b_r = sanitize_sample(in_b_r[i]);
        dst_l[i] = (a_l * g_out + b_l * g_in) as f32;
        dst_r[i] = (a_r * g_out + b_r * g_in) as f32;
    }
    len
}

pub fn splice_clips_with_crossfade(
    clip_a_l: &[f32],
    clip_a_r: &[f32],
    clip_b_l: &[f32],
    clip_b_r: &[f32],
    config: &CrossfadeConfig,
) -> (Vec<f32>, Vec<f32>) {
    let len_a = clip_a_l.len().min(clip_a_r.len());
    let len_b = clip_b_l.len().min(clip_b_r.len());
    let overlap = config.overlap_frames.min(len_a).min(len_b);
    let total_len = len_a + len_b - overlap;

    let mut out_l = vec![0.0_f32; total_len];
    let mut out_r = vec![0.0_f32; total_len];

    let head_len = len_a - overlap;
    out_l[..head_len].copy_from_slice(&clip_a_l[..head_len]);
    out_r[..head_len].copy_from_slice(&clip_a_r[..head_len]);

    if overlap > 0 {
        let effective_cfg = CrossfadeConfig {
            overlap_frames: overlap,
            curve: config.curve,
            log_steepness: config.log_steepness,
        };
        render_crossfade_block(
            &clip_a_l[head_len..len_a],
            &clip_a_r[head_len..len_a],
            &clip_b_l[..overlap],
            &clip_b_r[..overlap],
            0,
            &effective_cfg,
            &mut out_l[head_len..len_a],
            &mut out_r[head_len..len_a],
        );
    }

    let tail_len = len_b - overlap;
    if tail_len > 0 {
        out_l[len_a..total_len].copy_from_slice(&clip_b_l[overlap..len_b]);
        out_r[len_a..total_len].copy_from_slice(&clip_b_r[overlap..len_b]);
    }

    (out_l, out_r)
}

fn sanitize_sample(sample: f32) -> f64 {
    let v = f64::from(sample);
    if v.is_finite() { v } else { 0.0 }
}
