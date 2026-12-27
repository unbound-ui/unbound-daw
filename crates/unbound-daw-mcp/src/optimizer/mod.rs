pub mod features;
pub mod search;
pub mod session;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::ParamValue;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::error::McpError;
use crate::optimizer::features::{
    FeatureWeights, TargetAcousticFeatures, compute_feature_distance,
};
use crate::optimizer::search::{
    OptimizableParam, ParamDomain, SplitMix64, apply_candidate_to_project, extract_param_space,
};
use crate::telemetry_gate::{
    AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport, GateVerdictStatus,
    analyze_stereo_detailed_report, evaluate_acoustic_gate,
};

pub const DEFAULT_MAX_ITERATIONS: usize = 24;
pub const HARD_MAX_ITERATIONS: usize = 128;
pub const DEFAULT_TARGET_DISTANCE_THRESHOLD: f64 = 0.15;
pub const DEFAULT_PATIENCE: usize = 6;
pub const DEFAULT_MAX_TOTAL_RENDER_SECS: f64 = 120.0;
pub use session::{
    AudioToPatchInputSource, AudioToPatchSession, AudioToPatchSessionConfig,
    DEFAULT_STEP_BATCH_SIZE, MAX_SESSION_CANDIDATES, MAX_STEP_BATCH_SIZE,
    compute_candidate_confidence,
};

pub const DEFAULT_SINGLE_RENDER_MAX_SECS: f64 = 10.0;

pub(crate) const MIN_IMPROVEMENT: f64 = 1e-4;
pub(crate) const INITIAL_STEP_SIZE: f64 = 0.25;
pub(crate) const MIN_STEP_SIZE: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationStopReason {
    Converged,
    BudgetExhausted,
    Stagnated,
    NoFeasibleCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationApplyMode {
    #[default]
    Preview,
    Commit,
    DryRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationStatus {
    Converged,
    AppliedBest,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimizedParamChange {
    pub node_id: PatchNodeId,
    pub param_key: String,
    pub before: ParamValue,
    pub after: ParamValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationTraceEntry {
    pub iteration: usize,
    pub distance: f64,
    pub best_distance_so_far: f64,
    pub gate_status: GateVerdictStatus,
    pub accepted: bool,
}

#[derive(Debug, Clone)]
pub struct OptimizationConfig {
    pub track_id: TrackId,
    pub node_ids: Option<Vec<PatchNodeId>>,
    pub param_keys: Option<Vec<String>>,
    pub target_features: TargetAcousticFeatures,
    pub weights: FeatureWeights,
    pub sample_rate: SampleRate,
    pub render_seed: RenderSeed,
    pub optimizer_seed: u64,
    pub tick_range: TickRange,
    pub max_iterations: usize,
    pub max_total_render_secs: f64,
    pub target_distance_threshold: f64,
    pub patience: usize,
    pub policy: AcousticGatePolicy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationOutcome {
    pub stop_reason: OptimizationStopReason,
    pub evaluations: usize,
    pub optimizer_seed: u64,
    pub render_seed: u64,
    pub baseline_distance: f64,
    pub best_distance: f64,
    pub best_feasible: bool,
    pub baseline_report: DetailedAcousticReport,
    pub best_report: DetailedAcousticReport,
    pub best_verdict: AcousticGateVerdict,
    pub best_params: Vec<OptimizedParamChange>,
    pub trace: Vec<OptimizationTraceEntry>,
}

pub(crate) struct EvalResult {
    pub(crate) report: DetailedAcousticReport,
    pub(crate) verdict: AcousticGateVerdict,
    pub(crate) distance: f64,
    pub(crate) feasible: bool,
}

struct SearchState {
    evaluations: usize,
    total_render_secs: f64,
    best_feasible: bool,
    best_distance: f64,
    best_unit: Vec<f64>,
    best_values: Vec<ParamValue>,
    best_report: DetailedAcousticReport,
    best_verdict: AcousticGateVerdict,
    trace: Vec<OptimizationTraceEntry>,
}

pub fn run_audio_to_patch_optimization(
    base_project: &Arc<Project>,
    config: &OptimizationConfig,
    registry: &DspNodeRegistry,
) -> Result<OptimizationOutcome, McpError> {
    validate_config(config)?;

    let sample_range = base_project.timebase.tick_range_to_sample_range(
        config.tick_range,
        config.sample_rate,
        RoundingMode::Nearest,
    )?;
    let frame_count = sample_range
        .end()
        .get()
        .saturating_sub(sample_range.start().get());
    if frame_count == 0 {
        return Err(McpError::TelemetryInvalid(
            "render sample range resolved to zero frames".to_string(),
        ));
    }
    let single_render_secs = (frame_count as f64) / (config.sample_rate.get() as f64);
    let single_limit = DEFAULT_SINGLE_RENDER_MAX_SECS.min(config.max_total_render_secs);
    if single_render_secs > single_limit {
        return Err(McpError::TelemetryInvalid(format!(
            "single render duration {single_render_secs:.3}s exceeds limit {single_limit:.3}s"
        )));
    }

    let space = extract_param_space(
        base_project,
        config.track_id,
        config.node_ids.as_deref(),
        config.param_keys.as_deref(),
        registry,
    )?;

    let initial_values: Vec<ParamValue> = space.iter().map(|p| p.initial.clone()).collect();
    let initial_unit: Vec<f64> = space.iter().map(|p| p.domain.to_unit(&p.initial)).collect();

    let baseline_eval = evaluate_snapshot(
        base_project,
        config,
        sample_range.start(),
        sample_range.end(),
        registry,
    )?;

    let mut state = SearchState {
        evaluations: 1,
        total_render_secs: single_render_secs,
        best_feasible: baseline_eval.feasible,
        best_distance: baseline_eval.distance,
        best_unit: initial_unit,
        best_values: initial_values,
        best_report: baseline_eval.report,
        best_verdict: baseline_eval.verdict.clone(),
        trace: vec![OptimizationTraceEntry {
            iteration: 0,
            distance: baseline_eval.distance,
            best_distance_so_far: baseline_eval.distance,
            gate_status: baseline_eval.verdict.status,
            accepted: baseline_eval.feasible,
        }],
    };

    if state.best_feasible && state.best_distance <= config.target_distance_threshold {
        return Ok(finalize_outcome(
            OptimizationStopReason::Converged,
            config,
            baseline_eval.distance,
            baseline_eval.report,
            &space,
            state,
        ));
    }

    let mut rng = SplitMix64::new(config.optimizer_seed);
    let remaining_after_baseline = config.max_iterations.saturating_sub(1);
    let warm_start_budget = if remaining_after_baseline == 0 {
        0
    } else {
        ((config.max_iterations as f64 * 0.2).round() as usize)
            .max(2)
            .min(remaining_after_baseline)
    };

    let mut stop_reason: Option<OptimizationStopReason> = None;

    for stratum in 0..warm_start_budget {
        if !has_budget(&state, config, single_render_secs) {
            stop_reason = Some(OptimizationStopReason::BudgetExhausted);
            break;
        }
        let mut candidate_unit = Vec::with_capacity(space.len());
        let mut candidate_values = Vec::with_capacity(space.len());
        for param in &space {
            let u = (((stratum as f64) + rng.next_unit_f64()) / (warm_start_budget as f64))
                .clamp(0.0, 1.0);
            let val = param.domain.from_unit(u)?;
            candidate_unit.push(param.domain.to_unit(&val));
            candidate_values.push(val);
        }
        let converged = evaluate_and_record(
            base_project,
            config,
            sample_range.start(),
            sample_range.end(),
            single_render_secs,
            registry,
            &space,
            candidate_unit,
            candidate_values,
            &mut state,
        )?;
        if converged {
            stop_reason = Some(OptimizationStopReason::Converged);
            break;
        }
    }

    let mut step = INITIAL_STEP_SIZE;
    let mut no_improve_rounds = 0usize;

    while stop_reason.is_none() {
        if !has_budget(&state, config, single_render_secs) {
            stop_reason = Some(OptimizationStopReason::BudgetExhausted);
            break;
        }

        let mut round_improved = false;

        for dim in 0..space.len() {
            let probes = generate_dimension_probes(
                &space[dim],
                state.best_unit[dim],
                &state.best_values[dim],
                step,
            )?;
            for (probe_unit, probe_val) in probes {
                if !has_budget(&state, config, single_render_secs) {
                    stop_reason = Some(OptimizationStopReason::BudgetExhausted);
                    break;
                }
                let mut cand_unit = state.best_unit.clone();
                let mut cand_vals = state.best_values.clone();
                cand_unit[dim] = probe_unit;
                cand_vals[dim] = probe_val;

                let prev_best_dist = state.best_distance;
                let prev_feasible = state.best_feasible;
                let converged = evaluate_and_record(
                    base_project,
                    config,
                    sample_range.start(),
                    sample_range.end(),
                    single_render_secs,
                    registry,
                    &space,
                    cand_unit,
                    cand_vals,
                    &mut state,
                )?;
                if (!prev_feasible && state.best_feasible)
                    || (state.best_feasible
                        && state.best_distance + MIN_IMPROVEMENT < prev_best_dist)
                {
                    round_improved = true;
                }
                if converged {
                    stop_reason = Some(OptimizationStopReason::Converged);
                    break;
                }
            }
            if stop_reason.is_some() {
                break;
            }
        }

        if stop_reason.is_some() {
            break;
        }

        if round_improved {
            no_improve_rounds = 0;
        } else {
            no_improve_rounds += 1;
            step *= 0.5;

            if has_budget(&state, config, single_render_secs) {
                let mut cand_unit = Vec::with_capacity(space.len());
                let mut cand_vals = Vec::with_capacity(space.len());
                for (dim, param) in space.iter().enumerate() {
                    let delta = (2.0 * rng.next_unit_f64() - 1.0) * step;
                    let u = (state.best_unit[dim] + delta).clamp(0.0, 1.0);
                    let val = param.domain.from_unit(u)?;
                    cand_unit.push(param.domain.to_unit(&val));
                    cand_vals.push(val);
                }
                let prev_best_dist = state.best_distance;
                let prev_feasible = state.best_feasible;
                let converged = evaluate_and_record(
                    base_project,
                    config,
                    sample_range.start(),
                    sample_range.end(),
                    single_render_secs,
                    registry,
                    &space,
                    cand_unit,
                    cand_vals,
                    &mut state,
                )?;
                if converged {
                    stop_reason = Some(OptimizationStopReason::Converged);
                    break;
                }
                if (!prev_feasible && state.best_feasible)
                    || (state.best_feasible
                        && state.best_distance + MIN_IMPROVEMENT < prev_best_dist)
                {
                    no_improve_rounds = 0;
                    continue;
                }
            }

            if no_improve_rounds >= config.patience || step < MIN_STEP_SIZE {
                stop_reason = Some(if state.best_feasible {
                    OptimizationStopReason::Stagnated
                } else {
                    OptimizationStopReason::NoFeasibleCandidate
                });
            }
        }
    }

    let final_reason = match stop_reason {
        Some(OptimizationStopReason::BudgetExhausted) if !state.best_feasible => {
            OptimizationStopReason::NoFeasibleCandidate
        }
        Some(reason) => reason,
        None => {
            if state.best_feasible {
                OptimizationStopReason::BudgetExhausted
            } else {
                OptimizationStopReason::NoFeasibleCandidate
            }
        }
    };

    Ok(finalize_outcome(
        final_reason,
        config,
        baseline_eval.distance,
        baseline_eval.report,
        &space,
        state,
    ))
}

pub(crate) fn validate_config(config: &OptimizationConfig) -> Result<(), McpError> {
    config.target_features.validate()?;
    config.weights.validate()?;
    config.policy.validate()?;
    if config.max_iterations == 0 || config.max_iterations > HARD_MAX_ITERATIONS {
        return Err(McpError::invalid_field(
            "max_iterations",
            format!("max_iterations must be within 1..={HARD_MAX_ITERATIONS}"),
        ));
    }
    if !config.max_total_render_secs.is_finite() || config.max_total_render_secs <= 0.0 {
        return Err(McpError::invalid_field(
            "max_total_render_secs",
            "max_total_render_secs must be finite and greater than zero",
        ));
    }
    if !config.target_distance_threshold.is_finite() || config.target_distance_threshold < 0.0 {
        return Err(McpError::invalid_field(
            "target_distance_threshold",
            "target_distance_threshold must be finite and non-negative",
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

fn has_budget(state: &SearchState, config: &OptimizationConfig, single_render_secs: f64) -> bool {
    state.evaluations < config.max_iterations
        && (state.total_render_secs + single_render_secs) <= config.max_total_render_secs + 1e-9
}

pub(crate) fn evaluate_snapshot(
    project: &Arc<Project>,
    config: &OptimizationConfig,
    start: unbound_daw_core::timebase::SampleFrame,
    end: unbound_daw_core::timebase::SampleFrame,
    registry: &DspNodeRegistry,
) -> Result<EvalResult, McpError> {
    let buffer = OfflineRenderer::render_buffer(
        project,
        config.sample_rate,
        config.render_seed,
        start,
        end,
        registry,
    )?;
    let report = analyze_stereo_detailed_report(&buffer.left, &buffer.right, config.sample_rate);
    let verdict = evaluate_acoustic_gate(&report, &config.policy);
    let distance = compute_feature_distance(&report, &config.target_features, &config.weights);
    let feasible = verdict.passed() && distance.is_finite();
    Ok(EvalResult {
        report,
        verdict,
        distance,
        feasible,
    })
}

#[expect(clippy::too_many_arguments)]
fn evaluate_and_record(
    base_project: &Arc<Project>,
    config: &OptimizationConfig,
    start: unbound_daw_core::timebase::SampleFrame,
    end: unbound_daw_core::timebase::SampleFrame,
    single_render_secs: f64,
    registry: &DspNodeRegistry,
    space: &[OptimizableParam],
    candidate_unit: Vec<f64>,
    candidate_values: Vec<ParamValue>,
    state: &mut SearchState,
) -> Result<bool, McpError> {
    let candidate_project = Arc::new(apply_candidate_to_project(
        base_project,
        config.track_id,
        space,
        &candidate_values,
        registry,
    )?);
    let eval = evaluate_snapshot(&candidate_project, config, start, end, registry)?;
    let iteration = state.evaluations;
    state.evaluations += 1;
    state.total_render_secs += single_render_secs;

    let accepted = if !eval.feasible {
        false
    } else if !state.best_feasible {
        true
    } else {
        eval.distance + MIN_IMPROVEMENT < state.best_distance
    };

    if accepted {
        state.best_feasible = true;
        state.best_distance = eval.distance;
        state.best_unit = candidate_unit;
        state.best_values = candidate_values;
        state.best_report = eval.report;
        state.best_verdict = eval.verdict.clone();
    }

    let best_so_far = if state.best_feasible {
        state.best_distance
    } else {
        state
            .trace
            .last()
            .map_or(eval.distance, |e| e.best_distance_so_far)
    };

    state.trace.push(OptimizationTraceEntry {
        iteration,
        distance: eval.distance,
        best_distance_so_far: best_so_far,
        gate_status: eval.verdict.status,
        accepted,
    });

    Ok(state.best_feasible && state.best_distance <= config.target_distance_threshold)
}

pub(crate) fn generate_dimension_probes(
    param: &OptimizableParam,
    current_unit: f64,
    current_val: &ParamValue,
    step: f64,
) -> Result<Vec<(f64, ParamValue)>, McpError> {
    let mut probes = Vec::new();
    match &param.domain {
        ParamDomain::Float { .. } | ParamDomain::Int { .. } => {
            for candidate_u in [
                (current_unit + step).clamp(0.0, 1.0),
                (current_unit - step).clamp(0.0, 1.0),
            ] {
                let val = param.domain.from_unit(candidate_u)?;
                if &val != current_val && !probes.iter().any(|(_, existing)| existing == &val) {
                    probes.push((param.domain.to_unit(&val), val));
                }
            }
        }
        ParamDomain::Bool => {
            let flipped = !matches!(current_val, ParamValue::Bool(true));
            let val = ParamValue::Bool(flipped);
            probes.push((param.domain.to_unit(&val), val));
        }
        ParamDomain::Enum { variants } => {
            for variant in variants {
                let val = ParamValue::Enum(variant.clone());
                if &val != current_val {
                    probes.push((param.domain.to_unit(&val), val));
                }
            }
        }
    }
    Ok(probes)
}

fn finalize_outcome(
    stop_reason: OptimizationStopReason,
    config: &OptimizationConfig,
    baseline_distance: f64,
    baseline_report: DetailedAcousticReport,
    space: &[OptimizableParam],
    state: SearchState,
) -> OptimizationOutcome {
    let mut best_params = Vec::new();
    for (param, after) in space.iter().zip(state.best_values) {
        if after != param.initial {
            best_params.push(OptimizedParamChange {
                node_id: param.node_id,
                param_key: param.key.as_str().to_string(),
                before: param.initial.clone(),
                after,
            });
        }
    }
    OptimizationOutcome {
        stop_reason,
        evaluations: state.evaluations,
        optimizer_seed: config.optimizer_seed,
        render_seed: config.render_seed.get(),
        baseline_distance,
        best_distance: state.best_distance,
        best_feasible: state.best_feasible,
        baseline_report,
        best_report: state.best_report,
        best_verdict: state.best_verdict,
        best_params,
        trace: state.trace,
    }
}
