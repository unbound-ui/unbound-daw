pub mod config;
pub mod evaluator;
pub mod features;
pub mod probes;
pub mod search;
pub mod session;

use std::sync::Arc;

use unbound_daw_core::model::Project;
use unbound_daw_core::patch::ParamValue;
use unbound_daw_core::timebase::RoundingMode;
use unbound_daw_dsp::DspNodeRegistry;

use crate::error::McpError;
use crate::optimizer::search::{SplitMix64, extract_param_space};

pub use config::{
    DEFAULT_MAX_ITERATIONS, DEFAULT_MAX_TOTAL_RENDER_SECS, DEFAULT_PATIENCE,
    DEFAULT_SINGLE_RENDER_MAX_SECS, DEFAULT_TARGET_DISTANCE_THRESHOLD, HARD_MAX_ITERATIONS,
    OptimizationApplyMode, OptimizationConfig, OptimizationOutcome, OptimizationStatus,
    OptimizationStopReason, OptimizationTraceEntry, OptimizedParamChange,
};
pub(crate) use config::{INITIAL_STEP_SIZE, MIN_IMPROVEMENT, MIN_STEP_SIZE, validate_config};
pub(crate) use evaluator::{
    EvalResult, SearchState, evaluate_and_record, evaluate_snapshot, finalize_outcome, has_budget,
};
pub(crate) use probes::{
    generate_dimension_probes, sample_local_perturbation, sample_warm_start_candidate,
};
pub use session::{
    AudioToPatchInputSource, AudioToPatchSession, AudioToPatchSessionConfig,
    DEFAULT_STEP_BATCH_SIZE, MAX_SESSION_CANDIDATES, MAX_STEP_BATCH_SIZE,
    compute_candidate_confidence,
};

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
        let (candidate_unit, candidate_values) =
            sample_warm_start_candidate(&space, stratum, warm_start_budget, &mut rng)?;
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
                let (cand_unit, cand_vals) =
                    sample_local_perturbation(&space, &state.best_unit, step, &mut rng)?;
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
