use std::sync::Arc;

use unbound_daw_core::model::Project;
use unbound_daw_core::patch::ParamValue;
use unbound_daw_core::timebase::SampleFrame;
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer};

use crate::error::McpError;
use crate::optimizer::config::{
    MIN_IMPROVEMENT, OptimizationConfig, OptimizationOutcome, OptimizationStopReason,
    OptimizationTraceEntry, OptimizedParamChange,
};
use crate::optimizer::features::compute_feature_distance;
use crate::optimizer::search::{OptimizableParam, apply_candidate_to_project};
use crate::telemetry_gate::{
    AcousticGateVerdict, DetailedAcousticReport, analyze_stereo_detailed_report,
    evaluate_acoustic_gate,
};

pub(crate) struct EvalResult {
    pub(crate) report: DetailedAcousticReport,
    pub(crate) verdict: AcousticGateVerdict,
    pub(crate) distance: f64,
    pub(crate) feasible: bool,
}

pub(crate) struct SearchState {
    pub(crate) evaluations: usize,
    pub(crate) total_render_secs: f64,
    pub(crate) best_feasible: bool,
    pub(crate) best_distance: f64,
    pub(crate) best_unit: Vec<f64>,
    pub(crate) best_values: Vec<ParamValue>,
    pub(crate) best_report: DetailedAcousticReport,
    pub(crate) best_verdict: AcousticGateVerdict,
    pub(crate) trace: Vec<OptimizationTraceEntry>,
}

pub(crate) fn has_budget(
    state: &SearchState,
    config: &OptimizationConfig,
    single_render_secs: f64,
) -> bool {
    state.evaluations < config.max_iterations
        && (state.total_render_secs + single_render_secs) <= config.max_total_render_secs + 1e-9
}

pub(crate) fn evaluate_snapshot(
    project: &Arc<Project>,
    config: &OptimizationConfig,
    start: SampleFrame,
    end: SampleFrame,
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
pub(crate) fn evaluate_and_record(
    base_project: &Arc<Project>,
    config: &OptimizationConfig,
    start: SampleFrame,
    end: SampleFrame,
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

pub(crate) fn finalize_outcome(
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
