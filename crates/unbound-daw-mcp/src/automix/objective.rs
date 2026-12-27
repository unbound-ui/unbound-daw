use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use unbound_daw_core::acoustic::{
    AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus,
};
use unbound_daw_core::automix::{
    AutoMixCandidateView, AutoMixMaskingFinding, AutoMixTarget, AutoMixTrackStemSummary,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::automix::commands::build_automix_adjustments;
use crate::automix::masking::{compute_spectral_masking, render_track_stem};
use crate::automix::session::{AutoMixSessionConfig, AutoMixStopReason};
use crate::automix::space::AutoMixParam;
use crate::automix::{
    HARD_AUTOMIX_MAX_ITERATIONS, HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS, MAX_AUTOMIX_CANDIDATES,
};
use crate::error::McpError;
use crate::telemetry_gate::evaluate_acoustic_gate;

#[derive(Debug, Clone)]
pub(crate) struct AutoMixEvalResult {
    pub(crate) report: DetailedAcousticReport,
    pub(crate) verdict: AcousticGateVerdict,
    pub(crate) total_masking_score: f64,
    pub(crate) masking_findings: Vec<AutoMixMaskingFinding>,
    pub(crate) loss: f64,
    pub(crate) feasible: bool,
}

pub fn merge_automix_policy(
    policy: &AcousticGatePolicy,
    target: &AutoMixTarget,
) -> AcousticGatePolicy {
    let mut merged = policy.clone();
    merged.max_true_peak_dbtp = Some(match merged.max_true_peak_dbtp {
        Some(existing) => existing.min(target.max_true_peak_dbtp),
        None => target.max_true_peak_dbtp,
    });
    merged.max_nan_inf = Some(0);
    if merged.max_clip_sample_count.is_none() {
        merged.max_clip_sample_count = Some(0);
    }
    merged
}

pub fn compute_automix_loss(
    report: &DetailedAcousticReport,
    total_masking_score: f64,
    space: &[AutoMixParam],
    values: &[f64],
    target: &AutoMixTarget,
) -> f64 {
    if !report.integrated_lufs.is_finite()
        || !report.true_peak_dbtp.is_finite()
        || !total_masking_score.is_finite()
        || report.core.nan_inf_count > 0
    {
        return f64::INFINITY;
    }

    let lufs_err = (report.integrated_lufs - target.target_integrated_lufs).abs() / 3.0;
    let lufs_term = lufs_err * lufs_err;

    let crest_penalty = report.acoustic_features.map_or(0.0, |features| {
        let crest = features.envelope_profile.crest_factor_db;
        if !crest.is_finite() {
            return 0.0;
        }
        let mut p = 0.0;
        if let Some(min_crest) = target.min_crest_factor_db
            && crest < min_crest
        {
            let d = (min_crest - crest) / 3.0;
            p += d * d;
        }
        if let Some(max_crest) = target.max_crest_factor_db
            && crest > max_crest
        {
            let d = (crest - max_crest) / 3.0;
            p += d * d;
        }
        p
    });

    let reg_term = if space.is_empty() {
        0.0
    } else {
        let sum_sq: f64 = space
            .iter()
            .zip(values.iter())
            .map(|(p, &v)| {
                let du = p.to_unit(v) - p.to_unit(p.initial);
                du * du
            })
            .sum();
        sum_sq / (space.len() as f64)
    };

    target.loudness_weight * lufs_term
        + target.masking_penalty_weight * total_masking_score
        + target.dynamics_weight * crest_penalty
        + target.regularization_weight * reg_term
}

pub fn compute_automix_confidence(loss: f64, gate_status: GateVerdictStatus) -> f64 {
    let gate_factor = match gate_status {
        GateVerdictStatus::Pass => 1.0,
        GateVerdictStatus::Warning => 0.85,
        GateVerdictStatus::Fail => 0.0,
    };
    if !loss.is_finite() || loss < 0.0 || gate_factor == 0.0 {
        return 0.0;
    }
    ((1.0 / (1.0 + loss)) * gate_factor).clamp(0.0, 1.0)
}

pub fn is_automix_converged(
    report: &DetailedAcousticReport,
    loss: f64,
    target: &AutoMixTarget,
    threshold: f64,
) -> bool {
    loss.is_finite()
        && loss <= threshold
        && report.integrated_lufs.is_finite()
        && (report.integrated_lufs - target.target_integrated_lufs).abs()
            <= target.lufs_tolerance_db
        && report.true_peak_dbtp.is_finite()
        && report.true_peak_dbtp <= target.max_true_peak_dbtp
}

pub(crate) fn validate_automix_config(config: &AutoMixSessionConfig) -> Result<(), McpError> {
    config.target.validate()?;
    config.policy.validate()?;
    if config.max_iterations == 0 || config.max_iterations > HARD_AUTOMIX_MAX_ITERATIONS {
        return Err(McpError::invalid_field(
            "max_iterations",
            format!("max_iterations must be within 1..={HARD_AUTOMIX_MAX_ITERATIONS}"),
        ));
    }
    if !config.max_total_render_secs.is_finite()
        || config.max_total_render_secs <= 0.0
        || config.max_total_render_secs > HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS
    {
        return Err(McpError::invalid_field(
            "max_total_render_secs",
            format!(
                "max_total_render_secs must be finite and within (0.0, {HARD_AUTOMIX_MAX_TOTAL_RENDER_SECS}]"
            ),
        ));
    }
    if !config.target_loss_threshold.is_finite() || config.target_loss_threshold < 0.0 {
        return Err(McpError::invalid_field(
            "target_loss_threshold",
            "target_loss_threshold must be finite and non-negative",
        ));
    }
    if config.patience == 0 {
        return Err(McpError::invalid_field(
            "patience",
            "patience must be at least 1",
        ));
    }
    Ok(())
}

pub(crate) fn insert_ranked_candidate(
    candidates: &mut Vec<(AutoMixCandidateView, Vec<f64>)>,
    space: &[AutoMixParam],
    iteration: usize,
    values: &[f64],
    eval: &AutoMixEvalResult,
    baseline_loss: f64,
    baseline_masking_score: f64,
) {
    let improvement_ratio =
        ((baseline_loss - eval.loss) / baseline_loss.max(1e-9)).clamp(-1.0, 1.0);
    let confidence = compute_automix_confidence(eval.loss, eval.verdict.status);
    let adjustments = build_automix_adjustments(space, values);

    let view = AutoMixCandidateView {
        candidate_index: 0,
        iteration,
        loss: eval.loss,
        baseline_loss,
        improvement_ratio,
        confidence,
        total_masking_score: eval.total_masking_score,
        baseline_masking_score,
        gate_status: eval.verdict.status,
        feasible: eval.feasible,
        adjustments,
        masking_findings: eval.masking_findings.clone(),
        report: eval.report,
        verdict: eval.verdict.clone(),
    };

    if let Some(existing) = candidates
        .iter_mut()
        .find(|(c, _)| c.adjustments == view.adjustments)
    {
        if view.loss < existing.0.loss
            || (view.loss == existing.0.loss && view.iteration < existing.0.iteration)
        {
            *existing = (view, values.to_vec());
        }
    } else {
        candidates.push((view, values.to_vec()));
    }

    candidates.sort_by(|(a, _), (b, _)| {
        b.feasible
            .cmp(&a.feasible)
            .then_with(|| a.loss.total_cmp(&b.loss))
            .then_with(|| a.iteration.cmp(&b.iteration))
    });
    candidates.truncate(MAX_AUTOMIX_CANDIDATES);
    for (idx, (item, _)) in candidates.iter_mut().enumerate() {
        item.candidate_index = idx;
    }
}

pub(crate) fn stop_reason_str(reason: AutoMixStopReason) -> &'static str {
    match reason {
        AutoMixStopReason::Converged => "converged",
        AutoMixStopReason::BudgetExhausted => "budget_exhausted",
        AutoMixStopReason::Stagnated => "stagnated",
        AutoMixStopReason::NoFeasibleCandidate => "no_feasible_candidate",
    }
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn evaluate_project_with_stems(
    project: &Arc<Project>,
    active_tracks: &[TrackId],
    space: &[AutoMixParam],
    values: &[f64],
    dirty_tracks: &BTreeSet<TrackId>,
    cached_stems: &BTreeMap<TrackId, AutoMixTrackStemSummary>,
    target: &AutoMixTarget,
    merged_policy: &AcousticGatePolicy,
    sample_rate: SampleRate,
    render_seed: RenderSeed,
    sample_start: SampleFrame,
    sample_end: SampleFrame,
    single_render_secs: f64,
    elapsed_render_secs: &mut f64,
    max_total_render_secs: f64,
    registry: &DspNodeRegistry,
) -> Result<
    (
        AutoMixEvalResult,
        BTreeMap<TrackId, AutoMixTrackStemSummary>,
    ),
    McpError,
> {
    let full = OfflineRenderer::render_buffer_detailed(
        project,
        sample_rate,
        render_seed,
        sample_start,
        sample_end,
        registry,
    )?;
    *elapsed_render_secs += single_render_secs;

    let mut stems = cached_stems.clone();
    for &track_id in active_tracks {
        if !dirty_tracks.contains(&track_id) && stems.contains_key(&track_id) {
            continue;
        }
        if (*elapsed_render_secs + single_render_secs) > max_total_render_secs + 1e-9
            && stems.contains_key(&track_id)
        {
            continue;
        }
        let role = target
            .track_roles
            .get(&track_id)
            .copied()
            .unwrap_or_default();
        let stem = render_track_stem(
            project,
            track_id,
            role,
            sample_rate,
            render_seed,
            sample_start,
            sample_end,
            registry,
        )?;
        *elapsed_render_secs += single_render_secs;
        stems.insert(track_id, stem);
    }

    let stem_vec: Vec<AutoMixTrackStemSummary> = stems.values().cloned().collect();
    let (total_masking_score, masking_findings) = compute_spectral_masking(&stem_vec);
    let verdict = evaluate_acoustic_gate(&full.report, merged_policy);
    let loss = compute_automix_loss(&full.report, total_masking_score, space, values, target);
    let feasible = verdict.passed()
        && loss.is_finite()
        && full.report.core.nan_inf_count == 0
        && full.report.true_peak_dbtp <= target.max_true_peak_dbtp + 1e-6;

    Ok((
        AutoMixEvalResult {
            report: full.report,
            verdict,
            total_masking_score,
            masking_findings,
            loss,
            feasible,
        },
        stems,
    ))
}
