use std::sync::Arc;

use unbound_daw_core::audio_to_patch::{AudioToPatchSessionSnapshot, AudioToPatchStage};
use unbound_daw_core::patch::ParamValue;
use unbound_daw_dsp::DspNodeRegistry;

use crate::error::McpError;
use crate::optimizer::search::apply_candidate_to_project;
use crate::optimizer::session::state::{AudioToPatchSession, MAX_STEP_BATCH_SIZE, SearchPhase};
use crate::optimizer::{
    MIN_IMPROVEMENT, MIN_STEP_SIZE, OptimizationStopReason, evaluate_snapshot,
    generate_dimension_probes,
};

impl AudioToPatchSession {
    pub fn step_batch(
        &mut self,
        max_steps: usize,
        registry: &DspNodeRegistry,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        if max_steps == 0 || max_steps > MAX_STEP_BATCH_SIZE {
            return Err(McpError::invalid_field(
                "max_steps",
                format!("max_steps must be within 1..={MAX_STEP_BATCH_SIZE}"),
            ));
        }
        if self.stage != AudioToPatchStage::Optimizing {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} cannot step in stage {:?}",
                self.session_id.get(),
                self.stage
            )));
        }

        for _ in 0..max_steps {
            if self.stage != AudioToPatchStage::Optimizing {
                break;
            }
            let keep_going = self.step_once(registry)?;
            if !keep_going {
                break;
            }
        }

        Ok(self.snapshot())
    }

    pub fn run_to_completion(
        &mut self,
        registry: &DspNodeRegistry,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        while self.stage == AudioToPatchStage::Optimizing {
            let keep_going = self.step_once(registry)?;
            if !keep_going {
                break;
            }
        }
        Ok(self.snapshot())
    }

    fn has_budget(&self) -> bool {
        self.completed_iterations < self.max_iterations
            && (self.elapsed_render_secs + self.single_render_secs)
                <= self.max_total_render_secs + 1e-9
    }

    fn step_once(&mut self, registry: &DspNodeRegistry) -> Result<bool, McpError> {
        let phase = std::mem::replace(&mut self.phase, SearchPhase::Finished);
        let config_patience = self.config.as_ref().map_or(1, |c| c.patience);
        let max_iterations = self.max_iterations;

        match phase {
            SearchPhase::Baseline => {
                let config = self
                    .config
                    .as_ref()
                    .ok_or_else(|| McpError::Internal("missing session config".to_string()))?;
                let eval = evaluate_snapshot(
                    &self.base_project,
                    config,
                    self.sample_start,
                    self.sample_end,
                    registry,
                )?;
                let target_threshold = config.target_distance_threshold;
                self.completed_iterations = 1;
                self.elapsed_render_secs = self.single_render_secs;
                self.baseline_distance = Some(eval.distance);
                self.current_distance = Some(eval.distance);

                let initial_vals = self.best_values.clone();
                if eval.feasible {
                    self.best_feasible = true;
                    self.best_distance = Some(eval.distance);
                    self.record_feasible_candidate(0, &initial_vals, &eval);
                }

                if self.best_feasible
                    && self
                        .best_distance
                        .is_some_and(|best| best <= target_threshold)
                {
                    self.finish_search(OptimizationStopReason::Converged);
                    return Ok(false);
                }

                let remaining = max_iterations.saturating_sub(1);
                let warm_start_budget = if remaining == 0 {
                    0
                } else {
                    ((max_iterations as f64 * 0.2).round() as usize)
                        .max(2)
                        .min(remaining)
                };

                if !self.has_budget() {
                    let reason = if self.best_feasible {
                        OptimizationStopReason::BudgetExhausted
                    } else {
                        OptimizationStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason);
                    return Ok(false);
                }

                self.phase = if warm_start_budget > 0 {
                    SearchPhase::WarmStart {
                        stratum: 0,
                        total: warm_start_budget,
                    }
                } else {
                    SearchPhase::CoordinateSearch {
                        dim: 0,
                        probe_idx: 0,
                        probes: Vec::new(),
                        round_improved: false,
                    }
                };
                Ok(true)
            }
            SearchPhase::WarmStart { stratum, total } => {
                if !self.has_budget() {
                    let reason = if self.best_feasible {
                        OptimizationStopReason::BudgetExhausted
                    } else {
                        OptimizationStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason);
                    return Ok(false);
                }

                let mut candidate_unit = Vec::with_capacity(self.space.len());
                let mut candidate_values = Vec::with_capacity(self.space.len());
                for param in &self.space {
                    let u = (((stratum as f64) + self.rng.next_unit_f64()) / (total as f64))
                        .clamp(0.0, 1.0);
                    let val = param.domain.from_unit(u)?;
                    candidate_unit.push(param.domain.to_unit(&val));
                    candidate_values.push(val);
                }

                let converged =
                    self.evaluate_candidate(candidate_unit, candidate_values, registry)?;
                if converged {
                    self.finish_search(OptimizationStopReason::Converged);
                    return Ok(false);
                }

                let next_stratum = stratum + 1;
                if next_stratum < total {
                    self.phase = SearchPhase::WarmStart {
                        stratum: next_stratum,
                        total,
                    };
                } else {
                    self.phase = SearchPhase::CoordinateSearch {
                        dim: 0,
                        probe_idx: 0,
                        probes: Vec::new(),
                        round_improved: false,
                    };
                }
                Ok(true)
            }
            SearchPhase::CoordinateSearch {
                mut dim,
                mut probe_idx,
                mut probes,
                mut round_improved,
            } => loop {
                if !self.has_budget() {
                    let reason = if self.best_feasible {
                        OptimizationStopReason::BudgetExhausted
                    } else {
                        OptimizationStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason);
                    return Ok(false);
                }

                if dim >= self.space.len() {
                    if round_improved {
                        self.no_improve_rounds = 0;
                        dim = 0;
                        probe_idx = 0;
                        probes.clear();
                        round_improved = false;
                        continue;
                    }
                    self.no_improve_rounds += 1;
                    self.step_size *= 0.5;
                    self.phase = SearchPhase::RandomPerturbation;
                    return self.step_once(registry);
                }

                if probes.is_empty() {
                    probes = generate_dimension_probes(
                        &self.space[dim],
                        self.best_unit[dim],
                        &self.best_values[dim],
                        self.step_size,
                    )?;
                    probe_idx = 0;
                }

                if probe_idx >= probes.len() {
                    dim += 1;
                    probe_idx = 0;
                    probes.clear();
                    continue;
                }

                let (probe_unit, probe_val) = probes[probe_idx].clone();
                probe_idx += 1;

                let mut cand_unit = self.best_unit.clone();
                let mut cand_vals = self.best_values.clone();
                cand_unit[dim] = probe_unit;
                cand_vals[dim] = probe_val;

                let prev_best_dist = self.best_distance.unwrap_or(f64::INFINITY);
                let prev_feasible = self.best_feasible;
                let converged = self.evaluate_candidate(cand_unit, cand_vals, registry)?;

                if (!prev_feasible && self.best_feasible)
                    || (self.best_feasible
                        && self.best_distance.unwrap_or(f64::INFINITY) + MIN_IMPROVEMENT
                            < prev_best_dist)
                {
                    round_improved = true;
                }

                if converged {
                    self.finish_search(OptimizationStopReason::Converged);
                    return Ok(false);
                }

                self.phase = SearchPhase::CoordinateSearch {
                    dim,
                    probe_idx,
                    probes,
                    round_improved,
                };
                return Ok(true);
            },
            SearchPhase::RandomPerturbation => {
                if !self.has_budget() {
                    let reason = if self.best_feasible {
                        OptimizationStopReason::BudgetExhausted
                    } else {
                        OptimizationStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason);
                    return Ok(false);
                }

                let mut cand_unit = Vec::with_capacity(self.space.len());
                let mut cand_vals = Vec::with_capacity(self.space.len());
                for (dim, param) in self.space.iter().enumerate() {
                    let delta = (2.0 * self.rng.next_unit_f64() - 1.0) * self.step_size;
                    let u = (self.best_unit[dim] + delta).clamp(0.0, 1.0);
                    let val = param.domain.from_unit(u)?;
                    cand_unit.push(param.domain.to_unit(&val));
                    cand_vals.push(val);
                }

                let prev_best_dist = self.best_distance.unwrap_or(f64::INFINITY);
                let prev_feasible = self.best_feasible;
                let converged = self.evaluate_candidate(cand_unit, cand_vals, registry)?;
                if converged {
                    self.finish_search(OptimizationStopReason::Converged);
                    return Ok(false);
                }

                if (!prev_feasible && self.best_feasible)
                    || (self.best_feasible
                        && self.best_distance.unwrap_or(f64::INFINITY) + MIN_IMPROVEMENT
                            < prev_best_dist)
                {
                    self.no_improve_rounds = 0;
                    self.phase = SearchPhase::CoordinateSearch {
                        dim: 0,
                        probe_idx: 0,
                        probes: Vec::new(),
                        round_improved: false,
                    };
                    return Ok(true);
                }

                if self.no_improve_rounds >= config_patience || self.step_size < MIN_STEP_SIZE {
                    let reason = if self.best_feasible {
                        OptimizationStopReason::Stagnated
                    } else {
                        OptimizationStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason);
                    return Ok(false);
                }

                self.phase = SearchPhase::CoordinateSearch {
                    dim: 0,
                    probe_idx: 0,
                    probes: Vec::new(),
                    round_improved: false,
                };
                Ok(true)
            }
            SearchPhase::Finished => Ok(false),
        }
    }

    fn evaluate_candidate(
        &mut self,
        candidate_unit: Vec<f64>,
        candidate_values: Vec<ParamValue>,
        registry: &DspNodeRegistry,
    ) -> Result<bool, McpError> {
        let config = self
            .config
            .as_ref()
            .ok_or_else(|| McpError::Internal("missing session config".to_string()))?;
        let candidate_project = Arc::new(apply_candidate_to_project(
            &self.base_project,
            self.track_id,
            &self.space,
            &candidate_values,
            registry,
        )?);
        let eval = evaluate_snapshot(
            &candidate_project,
            config,
            self.sample_start,
            self.sample_end,
            registry,
        )?;
        let target_threshold = config.target_distance_threshold;
        let iteration = self.completed_iterations;
        self.completed_iterations += 1;
        self.elapsed_render_secs += self.single_render_secs;
        self.current_distance = Some(eval.distance);

        let accepted = if !eval.feasible {
            false
        } else if !self.best_feasible {
            true
        } else {
            eval.distance + MIN_IMPROVEMENT < self.best_distance.unwrap_or(f64::INFINITY)
        };

        if eval.feasible {
            self.record_feasible_candidate(iteration, &candidate_values, &eval);
        }

        if accepted {
            self.best_feasible = true;
            self.best_distance = Some(eval.distance);
            self.best_unit = candidate_unit;
            self.best_values = candidate_values;
        }

        Ok(self.best_feasible
            && self
                .best_distance
                .is_some_and(|best| best <= target_threshold))
    }
}
