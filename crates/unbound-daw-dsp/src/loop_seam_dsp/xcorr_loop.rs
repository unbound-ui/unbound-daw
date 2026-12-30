use super::error::LoopSeamDspError;
use super::xfade_loop::{CrossfadeCurve, evaluate_loop_crossfade_gains};
use super::zero_cross::{
    ZeroCrossSlope, find_nearest_zero_crossing, find_nearest_zero_crossing_stereo,
    matches_zero_crossing,
};
use super::{
    MAX_XCORR_WINDOW_FRAMES, MIN_CROSSFADE_FRAMES, MIN_LOOP_LENGTH_FRAMES,
    SEAM_OVERLAY_PREVIEW_POINTS, sanitize_f32,
};

const XCORR_EPSILON: f64 = 1.0e-12;
const AMP_MISMATCH_PENALTY: f64 = 0.20;
const WEIGHT_CORR: f64 = 0.70;
const WEIGHT_SLOPE: f64 = 0.30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopSearchConfig {
    pub desired_start_frame: usize,
    pub desired_end_frame: usize,
    pub search_radius_frames: usize,
    pub xcorr_half_window: usize,
    pub crossfade_frames: usize,
    pub slope: ZeroCrossSlope,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BestLoopResult {
    pub loop_start_frame: usize,
    pub loop_end_frame: usize,
    pub crossfade_frames: usize,
    pub seam_correlation: f32,
    pub slope_match: f32,
    pub seam_step_delta: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamDiscontinuityMetrics {
    pub step_amplitude: f32,
    pub slope_jump: f32,
    pub rms_ratio_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamOverlaySnapshot {
    pub pre_seam_tail: [f32; SEAM_OVERLAY_PREVIEW_POINTS],
    pub post_seam_head: [f32; SEAM_OVERLAY_PREVIEW_POINTS],
    pub blended_seam: [f32; SEAM_OVERLAY_PREVIEW_POINTS],
    pub seam_correlation: f32,
}

pub(crate) struct XcorrScratch {
    pub(crate) template_a: [f32; 2 * MAX_XCORR_WINDOW_FRAMES],
    pub(crate) template_da: [f32; 2 * MAX_XCORR_WINDOW_FRAMES],
    pub(crate) template_a_r: [f32; 2 * MAX_XCORR_WINDOW_FRAMES],
    pub(crate) template_da_r: [f32; 2 * MAX_XCORR_WINDOW_FRAMES],
}

impl XcorrScratch {
    pub(crate) fn new() -> Self {
        Self {
            template_a: [0.0; 2 * MAX_XCORR_WINDOW_FRAMES],
            template_da: [0.0; 2 * MAX_XCORR_WINDOW_FRAMES],
            template_a_r: [0.0; 2 * MAX_XCORR_WINDOW_FRAMES],
            template_da_r: [0.0; 2 * MAX_XCORR_WINDOW_FRAMES],
        }
    }
}

struct TemplateStats {
    sum_a2: f64,
    sum_da2: f64,
    rms_a: f64,
}

struct CandidateScore {
    score: f64,
    corr: f64,
    slope_corr: f64,
    step_delta: f32,
}

struct TemplateView<'a> {
    w_neg: usize,
    w_pos: usize,
    buf_a: &'a [f32],
    buf_da: &'a [f32],
    stats: TemplateStats,
}

fn fill_template(
    samples: &[f32],
    center: usize,
    w_neg: usize,
    w_pos: usize,
    buf_a: &mut [f32],
    buf_da: &mut [f32],
) -> TemplateStats {
    let total = w_neg + w_pos;
    let mut sum_a2 = 0.0_f64;
    let mut sum_da2 = 0.0_f64;
    let base = center - w_neg;

    for (i, slot) in buf_a.iter_mut().enumerate().take(total) {
        let val = sanitize_f32(samples[base + i]);
        *slot = val;
        sum_a2 += (val as f64) * (val as f64);
    }

    for i in 0..total {
        let da = if i > 0 {
            buf_a[i] - buf_a[i - 1]
        } else if base > 0 {
            buf_a[0] - sanitize_f32(samples[base - 1])
        } else {
            0.0
        };
        buf_da[i] = da;
        sum_da2 += (da as f64) * (da as f64);
    }

    let rms_a = if total > 0 {
        (sum_a2 / (total as f64)).sqrt()
    } else {
        0.0
    };

    TemplateStats {
        sum_a2,
        sum_da2,
        rms_a,
    }
}

#[inline]
fn compute_seam_step_delta(samples: &[f32], loop_start: usize, loop_end: usize) -> f32 {
    let target = sanitize_f32(samples[loop_start]);
    let continuation = if loop_end < samples.len() {
        sanitize_f32(samples[loop_end])
    } else if loop_end >= 2 {
        let prev1 = sanitize_f32(samples[loop_end - 1]);
        let prev2 = sanitize_f32(samples[loop_end - 2]);
        2.0 * prev1 - prev2
    } else {
        sanitize_f32(samples[loop_end - 1])
    };
    (continuation - target).abs()
}

fn evaluate_mono_candidate(
    samples: &[f32],
    loop_start: usize,
    cand_end: usize,
    tmpl: &TemplateView<'_>,
) -> CandidateScore {
    let total = tmpl.w_neg + tmpl.w_pos;
    let base = cand_end - tmpl.w_neg;

    let mut dot_ab = 0.0_f64;
    let mut sum_b2 = 0.0_f64;
    let mut dot_dab = 0.0_f64;
    let mut sum_db2 = 0.0_f64;

    let mut prev_b = if base > 0 {
        sanitize_f32(samples[base - 1])
    } else {
        sanitize_f32(samples[base])
    };

    for i in 0..total {
        let b = sanitize_f32(samples[base + i]);
        let db = if i == 0 && base == 0 { 0.0 } else { b - prev_b };
        prev_b = b;

        let a = tmpl.buf_a[i] as f64;
        let da = tmpl.buf_da[i] as f64;
        let bf = b as f64;
        let dbf = db as f64;

        dot_ab += a * bf;
        sum_b2 += bf * bf;
        dot_dab += da * dbf;
        sum_db2 += dbf * dbf;
    }

    let corr = if tmpl.stats.sum_a2 <= XCORR_EPSILON && sum_b2 <= XCORR_EPSILON {
        1.0
    } else {
        (dot_ab / (tmpl.stats.sum_a2 * sum_b2 + XCORR_EPSILON).sqrt()).clamp(-1.0, 1.0)
    };

    let slope_corr = if tmpl.stats.sum_da2 <= XCORR_EPSILON && sum_db2 <= XCORR_EPSILON {
        1.0
    } else {
        (dot_dab / (tmpl.stats.sum_da2 * sum_db2 + XCORR_EPSILON).sqrt()).clamp(-1.0, 1.0)
    };

    let rms_b = if total > 0 {
        (sum_b2 / (total as f64)).sqrt()
    } else {
        0.0
    };
    let amp_mismatch = (tmpl.stats.rms_a - rms_b).abs() / (tmpl.stats.rms_a + XCORR_EPSILON);
    let score =
        WEIGHT_CORR * corr + WEIGHT_SLOPE * slope_corr - AMP_MISMATCH_PENALTY * amp_mismatch;
    let step_delta = compute_seam_step_delta(samples, loop_start, cand_end);

    CandidateScore {
        score,
        corr,
        slope_corr,
        step_delta,
    }
}

pub(crate) fn find_best_loop_mono_with_scratch(
    scratch: &mut XcorrScratch,
    mono_samples: &[f32],
    cfg: &LoopSearchConfig,
) -> Result<BestLoopResult, LoopSeamDspError> {
    if mono_samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if mono_samples.len() < MIN_LOOP_LENGTH_FRAMES {
        return Err(LoopSeamDspError::BufferTooShort {
            len: mono_samples.len(),
            min_required: MIN_LOOP_LENGTH_FRAMES,
        });
    }
    if cfg.xcorr_half_window == 0 || cfg.xcorr_half_window > MAX_XCORR_WINDOW_FRAMES {
        return Err(LoopSeamDspError::InvalidWindowSize {
            window: cfg.xcorr_half_window,
            max_allowed: MAX_XCORR_WINDOW_FRAMES,
        });
    }
    if cfg.desired_start_frame >= cfg.desired_end_frame
        || cfg.desired_end_frame > mono_samples.len()
        || cfg.desired_end_frame - cfg.desired_start_frame < MIN_LOOP_LENGTH_FRAMES
    {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start: cfg.desired_start_frame,
            loop_end: cfg.desired_end_frame,
            buffer_len: mono_samples.len(),
        });
    }

    let start_radius = cfg
        .search_radius_frames
        .min((cfg.desired_end_frame - cfg.desired_start_frame) / 4);
    let snapped_start = find_nearest_zero_crossing(
        mono_samples,
        cfg.desired_start_frame,
        start_radius,
        cfg.slope,
    )?;

    let max_start = mono_samples.len().saturating_sub(MIN_LOOP_LENGTH_FRAMES);
    let loop_start = snapped_start.min(max_start);

    let end_lo = cfg
        .desired_end_frame
        .saturating_sub(cfg.search_radius_frames)
        .max(loop_start + MIN_LOOP_LENGTH_FRAMES);
    let end_hi = cfg
        .desired_end_frame
        .saturating_add(cfg.search_radius_frames)
        .min(mono_samples.len());

    if end_lo > end_hi {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start,
            loop_end: cfg.desired_end_frame,
            buffer_len: mono_samples.len(),
        });
    }

    let w_neg = cfg
        .xcorr_half_window
        .min(loop_start)
        .min(end_lo)
        .min(MAX_XCORR_WINDOW_FRAMES);
    let w_pos = cfg
        .xcorr_half_window
        .min(mono_samples.len().saturating_sub(loop_start))
        .min(mono_samples.len().saturating_sub(end_hi))
        .min(MAX_XCORR_WINDOW_FRAMES);

    let (w_neg, w_pos) = if w_neg + w_pos == 0 {
        (1.min(loop_start), 1.min(mono_samples.len() - end_hi))
    } else {
        (w_neg, w_pos)
    };

    let stats = fill_template(
        mono_samples,
        loop_start,
        w_neg,
        w_pos,
        &mut scratch.template_a,
        &mut scratch.template_da,
    );
    let tmpl = TemplateView {
        w_neg,
        w_pos,
        buf_a: &scratch.template_a,
        buf_da: &scratch.template_da,
        stats,
    };

    let mut best: Option<(usize, CandidateScore)> = None;
    let mut found_zc = false;

    for cand in end_lo..=end_hi {
        let is_zc = if cand > 0 && cand < mono_samples.len() {
            let prev = sanitize_f32(mono_samples[cand - 1]);
            let curr = sanitize_f32(mono_samples[cand]);
            matches_zero_crossing(prev, curr, cfg.slope).is_some()
        } else {
            false
        };
        if !is_zc {
            continue;
        }
        found_zc = true;
        let eval = evaluate_mono_candidate(mono_samples, loop_start, cand, &tmpl);
        let better = match &best {
            None => true,
            Some((_, prev_best)) => eval.score > prev_best.score,
        };
        if better {
            best = Some((cand, eval));
        }
    }

    if !found_zc {
        for cand in end_lo..=end_hi {
            let eval = evaluate_mono_candidate(mono_samples, loop_start, cand, &tmpl);
            let better = match &best {
                None => true,
                Some((_, prev_best)) => eval.score > prev_best.score,
            };
            if better {
                best = Some((cand, eval));
            }
        }
    }

    let (loop_end, best_score) = match best {
        Some(pair) => pair,
        None => {
            let fallback_end = cfg
                .desired_end_frame
                .clamp(loop_start + MIN_LOOP_LENGTH_FRAMES, mono_samples.len());
            let eval = evaluate_mono_candidate(mono_samples, loop_start, fallback_end, &tmpl);
            (fallback_end, eval)
        }
    };

    let max_xfade = ((loop_end - loop_start) / 2).min(loop_start);
    let crossfade_frames = cfg.crossfade_frames.min(max_xfade);

    Ok(BestLoopResult {
        loop_start_frame: loop_start,
        loop_end_frame: loop_end,
        crossfade_frames,
        seam_correlation: best_score.corr as f32,
        slope_match: best_score.slope_corr as f32,
        seam_step_delta: best_score.step_delta,
    })
}

pub(crate) fn find_best_loop_stereo_with_scratch(
    scratch: &mut XcorrScratch,
    left: &[f32],
    right: &[f32],
    cfg: &LoopSearchConfig,
) -> Result<BestLoopResult, LoopSeamDspError> {
    if left.len() != right.len() {
        return Err(LoopSeamDspError::StereoLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if left.len() < MIN_LOOP_LENGTH_FRAMES {
        return Err(LoopSeamDspError::BufferTooShort {
            len: left.len(),
            min_required: MIN_LOOP_LENGTH_FRAMES,
        });
    }
    if cfg.xcorr_half_window == 0 || cfg.xcorr_half_window > MAX_XCORR_WINDOW_FRAMES {
        return Err(LoopSeamDspError::InvalidWindowSize {
            window: cfg.xcorr_half_window,
            max_allowed: MAX_XCORR_WINDOW_FRAMES,
        });
    }
    if cfg.desired_start_frame >= cfg.desired_end_frame
        || cfg.desired_end_frame > left.len()
        || cfg.desired_end_frame - cfg.desired_start_frame < MIN_LOOP_LENGTH_FRAMES
    {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start: cfg.desired_start_frame,
            loop_end: cfg.desired_end_frame,
            buffer_len: left.len(),
        });
    }

    let start_radius = cfg
        .search_radius_frames
        .min((cfg.desired_end_frame - cfg.desired_start_frame) / 4);
    let snapped_start = find_nearest_zero_crossing_stereo(
        left,
        right,
        cfg.desired_start_frame,
        start_radius,
        cfg.slope,
    )?
    .frame;

    let max_start = left.len().saturating_sub(MIN_LOOP_LENGTH_FRAMES);
    let loop_start = snapped_start.min(max_start);

    let end_lo = cfg
        .desired_end_frame
        .saturating_sub(cfg.search_radius_frames)
        .max(loop_start + MIN_LOOP_LENGTH_FRAMES);
    let end_hi = cfg
        .desired_end_frame
        .saturating_add(cfg.search_radius_frames)
        .min(left.len());

    if end_lo > end_hi {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start,
            loop_end: cfg.desired_end_frame,
            buffer_len: left.len(),
        });
    }

    let w_neg = cfg
        .xcorr_half_window
        .min(loop_start)
        .min(end_lo)
        .min(MAX_XCORR_WINDOW_FRAMES);
    let w_pos = cfg
        .xcorr_half_window
        .min(left.len().saturating_sub(loop_start))
        .min(left.len().saturating_sub(end_hi))
        .min(MAX_XCORR_WINDOW_FRAMES);

    let (w_neg, w_pos) = if w_neg + w_pos == 0 {
        (1.min(loop_start), 1.min(left.len() - end_hi))
    } else {
        (w_neg, w_pos)
    };

    let stats_l = fill_template(
        left,
        loop_start,
        w_neg,
        w_pos,
        &mut scratch.template_a,
        &mut scratch.template_da,
    );
    let stats_r = fill_template(
        right,
        loop_start,
        w_neg,
        w_pos,
        &mut scratch.template_a_r,
        &mut scratch.template_da_r,
    );

    let total_energy = stats_l.sum_a2 + stats_r.sum_a2;
    let (wl, wr) = if total_energy > XCORR_EPSILON {
        (stats_l.sum_a2 / total_energy, stats_r.sum_a2 / total_energy)
    } else {
        (0.5, 0.5)
    };

    let tmpl_l = TemplateView {
        w_neg,
        w_pos,
        buf_a: &scratch.template_a,
        buf_da: &scratch.template_da,
        stats: stats_l,
    };
    let tmpl_r = TemplateView {
        w_neg,
        w_pos,
        buf_a: &scratch.template_a_r,
        buf_da: &scratch.template_da_r,
        stats: stats_r,
    };

    let mut best: Option<(usize, CandidateScore)> = None;
    let mut found_zc = false;

    for cand in end_lo..=end_hi {
        let is_zc = if cand > 0 && cand < left.len() {
            let zc_l = matches_zero_crossing(
                sanitize_f32(left[cand - 1]),
                sanitize_f32(left[cand]),
                cfg.slope,
            )
            .is_some();
            let zc_r = matches_zero_crossing(
                sanitize_f32(right[cand - 1]),
                sanitize_f32(right[cand]),
                cfg.slope,
            )
            .is_some();
            zc_l || zc_r
        } else {
            false
        };
        if !is_zc {
            continue;
        }
        found_zc = true;
        let eval_l = evaluate_mono_candidate(left, loop_start, cand, &tmpl_l);
        let eval_r = evaluate_mono_candidate(right, loop_start, cand, &tmpl_r);
        let joint = CandidateScore {
            score: wl * eval_l.score + wr * eval_r.score,
            corr: wl * eval_l.corr + wr * eval_r.corr,
            slope_corr: wl * eval_l.slope_corr + wr * eval_r.slope_corr,
            step_delta: eval_l.step_delta.max(eval_r.step_delta),
        };
        let better = match &best {
            None => true,
            Some((_, prev_best)) => joint.score > prev_best.score,
        };
        if better {
            best = Some((cand, joint));
        }
    }

    if !found_zc {
        for cand in end_lo..=end_hi {
            let eval_l = evaluate_mono_candidate(left, loop_start, cand, &tmpl_l);
            let eval_r = evaluate_mono_candidate(right, loop_start, cand, &tmpl_r);
            let joint = CandidateScore {
                score: wl * eval_l.score + wr * eval_r.score,
                corr: wl * eval_l.corr + wr * eval_r.corr,
                slope_corr: wl * eval_l.slope_corr + wr * eval_r.slope_corr,
                step_delta: eval_l.step_delta.max(eval_r.step_delta),
            };
            let better = match &best {
                None => true,
                Some((_, prev_best)) => joint.score > prev_best.score,
            };
            if better {
                best = Some((cand, joint));
            }
        }
    }

    let (loop_end, best_score) = match best {
        Some(pair) => pair,
        None => {
            let fallback_end = cfg
                .desired_end_frame
                .clamp(loop_start + MIN_LOOP_LENGTH_FRAMES, left.len());
            let eval_l = evaluate_mono_candidate(left, loop_start, fallback_end, &tmpl_l);
            let eval_r = evaluate_mono_candidate(right, loop_start, fallback_end, &tmpl_r);
            (
                fallback_end,
                CandidateScore {
                    score: wl * eval_l.score + wr * eval_r.score,
                    corr: wl * eval_l.corr + wr * eval_r.corr,
                    slope_corr: wl * eval_l.slope_corr + wr * eval_r.slope_corr,
                    step_delta: eval_l.step_delta.max(eval_r.step_delta),
                },
            )
        }
    };

    let max_xfade = ((loop_end - loop_start) / 2).min(loop_start);
    let crossfade_frames = cfg.crossfade_frames.min(max_xfade);

    Ok(BestLoopResult {
        loop_start_frame: loop_start,
        loop_end_frame: loop_end,
        crossfade_frames,
        seam_correlation: best_score.corr as f32,
        slope_match: best_score.slope_corr as f32,
        seam_step_delta: best_score.step_delta,
    })
}

pub fn measure_seam_discontinuity(
    mono_samples: &[f32],
    loop_start: usize,
    loop_end: usize,
) -> Result<SeamDiscontinuityMetrics, LoopSeamDspError> {
    if mono_samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if loop_start >= loop_end
        || loop_end > mono_samples.len()
        || loop_end - loop_start < MIN_LOOP_LENGTH_FRAMES
    {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start,
            loop_end,
            buffer_len: mono_samples.len(),
        });
    }

    let step_amplitude = compute_seam_step_delta(mono_samples, loop_start, loop_end);

    let slope_end = if loop_end < mono_samples.len() {
        sanitize_f32(mono_samples[loop_end]) - sanitize_f32(mono_samples[loop_end - 1])
    } else if loop_end >= 2 {
        sanitize_f32(mono_samples[loop_end - 1]) - sanitize_f32(mono_samples[loop_end - 2])
    } else {
        0.0
    };
    let slope_start = if loop_start > 0 {
        sanitize_f32(mono_samples[loop_start]) - sanitize_f32(mono_samples[loop_start - 1])
    } else if loop_start + 1 < mono_samples.len() {
        sanitize_f32(mono_samples[loop_start + 1]) - sanitize_f32(mono_samples[loop_start])
    } else {
        0.0
    };
    let slope_jump = (slope_end - slope_start).abs();

    let win = ((loop_end - loop_start) / 4).clamp(1, 256);
    let mut sum_head = 0.0_f64;
    let mut sum_tail = 0.0_f64;
    for k in 0..win {
        let h = sanitize_f32(mono_samples[loop_start + k]) as f64;
        let t = sanitize_f32(mono_samples[loop_end - win + k]) as f64;
        sum_head += h * h;
        sum_tail += t * t;
    }
    let rms_head = (sum_head / (win as f64)).sqrt();
    let rms_tail = (sum_tail / (win as f64)).sqrt();
    let rms_ratio_db = if rms_head <= 1.0e-12 && rms_tail <= 1.0e-12 {
        0.0
    } else {
        let ratio = (rms_tail + 1.0e-12) / (rms_head + 1.0e-12);
        (20.0 * ratio.log10()) as f32
    };

    Ok(SeamDiscontinuityMetrics {
        step_amplitude,
        slope_jump,
        rms_ratio_db,
    })
}

#[inline]
fn sample_linear_clamped(samples: &[f32], pos: f64) -> f32 {
    if !pos.is_finite() || pos < 0.0 {
        return 0.0;
    }
    let max_idx = samples.len().saturating_sub(1);
    let i0 = (pos.floor() as usize).min(max_idx);
    let i1 = (i0 + 1).min(max_idx);
    let frac = (pos - (i0 as f64)).clamp(0.0, 1.0);
    let s0 = sanitize_f32(samples[i0]) as f64;
    let s1 = sanitize_f32(samples[i1]) as f64;
    sanitize_f32((s0 + (s1 - s0) * frac) as f32)
}

pub fn build_seam_overlay_snapshot(
    mono_samples: &[f32],
    loop_start: usize,
    loop_end: usize,
    crossfade_frames: usize,
) -> Result<SeamOverlaySnapshot, LoopSeamDspError> {
    build_seam_overlay_snapshot_with_curve(
        mono_samples,
        loop_start,
        loop_end,
        crossfade_frames,
        CrossfadeCurve::EqualPower,
    )
}

pub fn build_seam_overlay_snapshot_with_curve(
    mono_samples: &[f32],
    loop_start: usize,
    loop_end: usize,
    crossfade_frames: usize,
    curve: CrossfadeCurve,
) -> Result<SeamOverlaySnapshot, LoopSeamDspError> {
    if mono_samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if loop_start >= loop_end
        || loop_end > mono_samples.len()
        || loop_end - loop_start < MIN_LOOP_LENGTH_FRAMES
    {
        return Err(LoopSeamDspError::InvalidLoopBounds {
            loop_start,
            loop_end,
            buffer_len: mono_samples.len(),
        });
    }
    let max_xfade = (loop_end - loop_start) / 2;
    if crossfade_frames > max_xfade {
        return Err(LoopSeamDspError::InvalidCrossfadeLength {
            crossfade_frames,
            max_allowed: max_xfade,
        });
    }

    let span = crossfade_frames.max(MIN_CROSSFADE_FRAMES).min(max_xfade);
    let mut pre_seam_tail = [0.0_f32; SEAM_OVERLAY_PREVIEW_POINTS];
    let mut post_seam_head = [0.0_f32; SEAM_OVERLAY_PREVIEW_POINTS];
    let mut blended_seam = [0.0_f32; SEAM_OVERLAY_PREVIEW_POINTS];

    let mut dot = 0.0_f64;
    let mut e_tail = 0.0_f64;
    let mut e_head = 0.0_f64;

    let tail_origin = (loop_end - span) as f64;
    let head_origin = (loop_start as f64) - (span as f64);

    for i in 0..SEAM_OVERLAY_PREVIEW_POINTS {
        let u = (i as f64 + 0.5) / (SEAM_OVERLAY_PREVIEW_POINTS as f64);
        let offset = u * (span as f64);
        let tail_val = sample_linear_clamped(mono_samples, tail_origin + offset);
        let head_val = sample_linear_clamped(mono_samples, head_origin + offset);
        let (g_out, g_in) = evaluate_loop_crossfade_gains(curve, u);
        let blend_val = sanitize_f32((g_out * (tail_val as f64) + g_in * (head_val as f64)) as f32);

        pre_seam_tail[i] = tail_val;
        post_seam_head[i] = head_val;
        blended_seam[i] = blend_val;

        let tf = tail_val as f64;
        let hf = head_val as f64;
        dot += tf * hf;
        e_tail += tf * tf;
        e_head += hf * hf;
    }

    let seam_correlation = if e_tail <= XCORR_EPSILON && e_head <= XCORR_EPSILON {
        1.0_f32
    } else {
        (dot / (e_tail * e_head + XCORR_EPSILON).sqrt()).clamp(-1.0, 1.0) as f32
    };

    Ok(SeamOverlaySnapshot {
        pre_seam_tail,
        post_seam_head,
        blended_seam,
        seam_correlation,
    })
}
