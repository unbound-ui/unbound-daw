use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::error::FilmSolverError;
use super::hitpoint::{HitPointMarker, MeterSignature, validate_and_sort_hitpoints};

const GOLDEN_RATIO_CONJUGATE: f64 = 0.618_033_988_749_894_9;
const GOLDEN_SECTION_ITERS: usize = 36;
const MAX_VALLEYS_PER_METER: usize = 32;
const MIN_BPM_SEPARATION: f64 = 0.25;
const SCORE_TIE_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempoConformRequest {
    pub hitpoints: Vec<HitPointMarker>,
    pub frame_rate: f64,
    pub anchor_seconds: f64,
    pub bpm_min: f64,
    pub bpm_max: f64,
    pub bpm_step: f64,
    pub candidate_meters: Vec<MeterSignature>,
    pub downbeat_weight: f64,
    pub smoothness_weight: f64,
    pub reference_bpm: Option<f64>,
    pub hit_tolerance_ms: f64,
    pub top_k: usize,
}

impl TempoConformRequest {
    pub fn validate(&self) -> Result<(), FilmSolverError> {
        if !self.frame_rate.is_finite() || self.frame_rate <= 0.0 {
            return Err(FilmSolverError::InvalidFrameRate(self.frame_rate));
        }
        if !self.anchor_seconds.is_finite() || self.anchor_seconds < 0.0 {
            return Err(FilmSolverError::InvalidAnchorSeconds(self.anchor_seconds));
        }
        if !self.bpm_min.is_finite()
            || !self.bpm_max.is_finite()
            || self.bpm_min <= 0.0
            || self.bpm_min > self.bpm_max
        {
            return Err(FilmSolverError::InvalidBpmRange {
                min_bpm: self.bpm_min,
                max_bpm: self.bpm_max,
            });
        }
        if !self.bpm_step.is_finite() || self.bpm_step <= 0.0 {
            return Err(FilmSolverError::InvalidBpmStep(self.bpm_step));
        }
        if self.candidate_meters.is_empty() {
            return Err(FilmSolverError::EmptyMeterCandidates);
        }
        for meter in &self.candidate_meters {
            meter.validate()?;
        }
        if !self.downbeat_weight.is_finite() || self.downbeat_weight < 0.0 {
            return Err(FilmSolverError::InvalidWeight {
                field: "downbeat_weight",
                value: self.downbeat_weight,
            });
        }
        if !self.smoothness_weight.is_finite() || self.smoothness_weight < 0.0 {
            return Err(FilmSolverError::InvalidWeight {
                field: "smoothness_weight",
                value: self.smoothness_weight,
            });
        }
        if let Some(ref_bpm) = self.reference_bpm
            && (!ref_bpm.is_finite() || ref_bpm <= 0.0)
        {
            return Err(FilmSolverError::InvalidReferenceBpm(ref_bpm));
        }
        if !self.hit_tolerance_ms.is_finite() || self.hit_tolerance_ms <= 0.0 {
            return Err(FilmSolverError::InvalidHitToleranceMs(
                self.hit_tolerance_ms,
            ));
        }
        if self.top_k == 0 {
            return Err(FilmSolverError::InvalidTopK(self.top_k));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitPointAlignment {
    pub hitpoint_id: String,
    pub time_seconds: f64,
    pub bar_index: i64,
    pub beat_in_bar: i64,
    pub error_ms: f64,
    pub error_frames: f64,
    pub on_downbeat: bool,
    pub on_beat: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempoConformCandidate {
    pub rank: usize,
    pub bpm: f64,
    pub meter: MeterSignature,
    pub total_score: f64,
    pub beat_error_score: f64,
    pub downbeat_error_score: f64,
    pub smoothness_penalty: f64,
    pub downbeat_hits: usize,
    pub beat_hits: usize,
    pub total_hitpoints: usize,
    pub max_error_ms: f64,
    pub max_error_frames: f64,
    pub weighted_rms_error_ms: f64,
    pub alignments: Vec<HitPointAlignment>,
}

struct ObjectiveBreakdown {
    total_score: f64,
    beat_error_score: f64,
    downbeat_error_score: f64,
    smoothness_penalty: f64,
}

fn evaluate_objective(
    hitpoints: &[HitPointMarker],
    anchor_seconds: f64,
    bpm: f64,
    meter: MeterSignature,
    downbeat_weight: f64,
    smoothness_weight: f64,
    reference_bpm: Option<f64>,
) -> ObjectiveBreakdown {
    let quarter_sec = 60.0 / bpm;
    let beat_sec = quarter_sec * meter.beat_unit_quarters();
    let bar_sec = quarter_sec * meter.bar_quarters();

    let mut beat_err_sum = 0.0;
    let mut downbeat_err_sum = 0.0;
    let mut weight_sum = 0.0;

    for hp in hitpoints {
        let dt = hp.time_seconds - anchor_seconds;
        let weight = hp.effective_weight();
        weight_sum += weight;

        let beat_pos = dt / beat_sec;
        let beat_phase_err = beat_pos - beat_pos.round();
        beat_err_sum += weight * beat_phase_err * beat_phase_err;

        if hp.force_downbeat {
            let bar_pos = dt / bar_sec;
            let bar_phase_err = bar_pos - bar_pos.round();
            downbeat_err_sum += weight * bar_phase_err * bar_phase_err;
        }
    }

    let inv_weight = if weight_sum > 0.0 {
        1.0 / weight_sum
    } else {
        1.0
    };
    let beat_error_score = beat_err_sum * inv_weight;
    let downbeat_error_score = downbeat_weight * downbeat_err_sum * inv_weight;
    let smoothness_penalty = match reference_bpm {
        Some(ref_bpm) => smoothness_weight * (bpm - ref_bpm).abs() / ref_bpm,
        None => 0.0,
    };
    let total_score = beat_error_score + downbeat_error_score + smoothness_penalty;

    ObjectiveBreakdown {
        total_score,
        beat_error_score,
        downbeat_error_score,
        smoothness_penalty,
    }
}

fn refine_bpm_golden_section(
    hitpoints: &[HitPointMarker],
    request: &TempoConformRequest,
    meter: MeterSignature,
    mut low: f64,
    mut high: f64,
) -> f64 {
    if (high - low).abs() <= 1e-12 {
        return low;
    }
    let mut x1 = high - GOLDEN_RATIO_CONJUGATE * (high - low);
    let mut x2 = low + GOLDEN_RATIO_CONJUGATE * (high - low);
    let mut f1 = evaluate_objective(
        hitpoints,
        request.anchor_seconds,
        x1,
        meter,
        request.downbeat_weight,
        request.smoothness_weight,
        request.reference_bpm,
    )
    .total_score;
    let mut f2 = evaluate_objective(
        hitpoints,
        request.anchor_seconds,
        x2,
        meter,
        request.downbeat_weight,
        request.smoothness_weight,
        request.reference_bpm,
    )
    .total_score;

    for _ in 0..GOLDEN_SECTION_ITERS {
        if f1 <= f2 {
            high = x2;
            x2 = x1;
            f2 = f1;
            x1 = high - GOLDEN_RATIO_CONJUGATE * (high - low);
            f1 = evaluate_objective(
                hitpoints,
                request.anchor_seconds,
                x1,
                meter,
                request.downbeat_weight,
                request.smoothness_weight,
                request.reference_bpm,
            )
            .total_score;
        } else {
            low = x1;
            x1 = x2;
            f1 = f2;
            x2 = low + GOLDEN_RATIO_CONJUGATE * (high - low);
            f2 = evaluate_objective(
                hitpoints,
                request.anchor_seconds,
                x2,
                meter,
                request.downbeat_weight,
                request.smoothness_weight,
                request.reference_bpm,
            )
            .total_score;
        }
    }

    let best_raw = 0.5 * (low + high);
    let rounded_centi = (best_raw * 100.0).round() / 100.0;
    if rounded_centi >= request.bpm_min && rounded_centi <= request.bpm_max {
        let s_raw = evaluate_objective(
            hitpoints,
            request.anchor_seconds,
            best_raw,
            meter,
            request.downbeat_weight,
            request.smoothness_weight,
            request.reference_bpm,
        )
        .total_score;
        let s_round = evaluate_objective(
            hitpoints,
            request.anchor_seconds,
            rounded_centi,
            meter,
            request.downbeat_weight,
            request.smoothness_weight,
            request.reference_bpm,
        )
        .total_score;
        if s_round <= s_raw + 1e-12 {
            return rounded_centi;
        }
    }
    best_raw
}

fn build_candidate(
    hitpoints: &[HitPointMarker],
    request: &TempoConformRequest,
    bpm: f64,
    meter: MeterSignature,
) -> TempoConformCandidate {
    let breakdown = evaluate_objective(
        hitpoints,
        request.anchor_seconds,
        bpm,
        meter,
        request.downbeat_weight,
        request.smoothness_weight,
        request.reference_bpm,
    );

    let quarter_sec = 60.0 / bpm;
    let beat_sec = quarter_sec * meter.beat_unit_quarters();
    let bar_sec = quarter_sec * meter.bar_quarters();
    let beats_per_bar = i64::from(meter.numerator);

    let mut alignments = Vec::with_capacity(hitpoints.len());
    let mut downbeat_hits = 0usize;
    let mut beat_hits = 0usize;
    let mut max_error_ms = 0.0f64;
    let mut weighted_sq_ms = 0.0f64;
    let mut weight_sum = 0.0f64;

    for hp in hitpoints {
        let dt = hp.time_seconds - request.anchor_seconds;
        let beat_pos = dt / beat_sec;
        let nearest_beat = beat_pos.round() as i64;
        let beat_err_ms = (beat_pos - (nearest_beat as f64)) * beat_sec * 1000.0;

        let bar_pos = dt / bar_sec;
        let nearest_bar = bar_pos.round() as i64;
        let downbeat_err_ms = (bar_pos - (nearest_bar as f64)) * bar_sec * 1000.0;

        let on_downbeat = downbeat_err_ms.abs() <= request.hit_tolerance_ms;
        let on_beat = beat_err_ms.abs() <= request.hit_tolerance_ms;
        if on_downbeat {
            downbeat_hits += 1;
        }
        if on_beat {
            beat_hits += 1;
        }

        let target_error_ms = if hp.force_downbeat {
            downbeat_err_ms
        } else {
            beat_err_ms
        };
        let error_frames = (target_error_ms / 1000.0) * request.frame_rate;
        let abs_err = target_error_ms.abs();
        if abs_err > max_error_ms {
            max_error_ms = abs_err;
        }

        let w = hp.effective_weight();
        weighted_sq_ms += w * target_error_ms * target_error_ms;
        weight_sum += w;

        let bar_index = nearest_beat.div_euclid(beats_per_bar) + 1;
        let beat_in_bar = nearest_beat.rem_euclid(beats_per_bar) + 1;

        alignments.push(HitPointAlignment {
            hitpoint_id: hp.id.clone(),
            time_seconds: hp.time_seconds,
            bar_index,
            beat_in_bar,
            error_ms: target_error_ms,
            error_frames,
            on_downbeat,
            on_beat,
        });
    }

    let weighted_rms_error_ms = if weight_sum > 0.0 {
        (weighted_sq_ms / weight_sum).sqrt()
    } else {
        0.0
    };
    let max_error_frames = (max_error_ms / 1000.0) * request.frame_rate;

    TempoConformCandidate {
        rank: 0,
        bpm,
        meter,
        total_score: breakdown.total_score,
        beat_error_score: breakdown.beat_error_score,
        downbeat_error_score: breakdown.downbeat_error_score,
        smoothness_penalty: breakdown.smoothness_penalty,
        downbeat_hits,
        beat_hits,
        total_hitpoints: hitpoints.len(),
        max_error_ms,
        max_error_frames,
        weighted_rms_error_ms,
        alignments,
    }
}

fn compare_candidates(a: &TempoConformCandidate, b: &TempoConformCandidate) -> Ordering {
    let score_diff = (a.total_score - b.total_score).abs();
    let score_ord = if score_diff <= SCORE_TIE_EPSILON {
        Ordering::Equal
    } else {
        a.total_score.total_cmp(&b.total_score)
    };
    score_ord
        .then_with(|| a.max_error_ms.total_cmp(&b.max_error_ms))
        .then_with(|| b.downbeat_hits.cmp(&a.downbeat_hits))
        .then_with(|| b.beat_hits.cmp(&a.beat_hits))
        .then_with(|| a.bpm.total_cmp(&b.bpm))
        .then_with(|| a.meter.cmp(&b.meter))
}

pub fn solve_tempo_conform(
    request: &TempoConformRequest,
) -> Result<Vec<TempoConformCandidate>, FilmSolverError> {
    request.validate()?;
    let hitpoints = validate_and_sort_hitpoints(&request.hitpoints)?;

    let unique_meters: BTreeSet<MeterSignature> =
        request.candidate_meters.iter().copied().collect();

    let span = request.bpm_max - request.bpm_min;
    let step_count = if span <= 0.0 {
        0usize
    } else {
        (span / request.bpm_step).ceil().max(1.0) as usize
    };

    let mut all_candidates: Vec<TempoConformCandidate> = Vec::new();

    for meter in unique_meters {
        let mut grid_bpms = Vec::with_capacity(step_count + 1);
        let mut grid_scores = Vec::with_capacity(step_count + 1);

        for idx in 0..=step_count {
            let bpm = if idx == step_count {
                request.bpm_max
            } else {
                (request.bpm_min + (idx as f64) * request.bpm_step).min(request.bpm_max)
            };
            let score = evaluate_objective(
                &hitpoints,
                request.anchor_seconds,
                bpm,
                meter,
                request.downbeat_weight,
                request.smoothness_weight,
                request.reference_bpm,
            )
            .total_score;
            grid_bpms.push(bpm);
            grid_scores.push(score);
        }

        let mut valley_indices: Vec<(usize, f64)> = Vec::new();
        let len = grid_scores.len();
        for idx in 0..len {
            let cur = grid_scores[idx];
            let left_ok = idx == 0 || cur <= grid_scores[idx - 1];
            let right_ok = idx + 1 == len || cur <= grid_scores[idx + 1];
            if left_ok && right_ok {
                valley_indices.push((idx, cur));
            }
        }
        valley_indices.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        valley_indices.truncate(MAX_VALLEYS_PER_METER);

        let mut meter_candidates: Vec<TempoConformCandidate> = Vec::new();
        for (idx, _) in valley_indices {
            let low = if idx == 0 {
                request.bpm_min
            } else {
                grid_bpms[idx - 1]
            };
            let high = if idx + 1 >= len {
                request.bpm_max
            } else {
                grid_bpms[idx + 1]
            };
            let refined_bpm = refine_bpm_golden_section(&hitpoints, request, meter, low, high);
            let candidate = build_candidate(&hitpoints, request, refined_bpm, meter);
            meter_candidates.push(candidate);
        }

        meter_candidates.sort_by(compare_candidates);
        let mut deduped_meter: Vec<TempoConformCandidate> = Vec::new();
        for cand in meter_candidates {
            let too_close = deduped_meter
                .iter()
                .any(|existing| (existing.bpm - cand.bpm).abs() < MIN_BPM_SEPARATION);
            if !too_close {
                deduped_meter.push(cand);
            }
        }
        all_candidates.extend(deduped_meter);
    }

    all_candidates.sort_by(compare_candidates);
    all_candidates.truncate(request.top_k);
    for (idx, cand) in all_candidates.iter_mut().enumerate() {
        cand.rank = idx + 1;
    }

    Ok(all_candidates)
}
