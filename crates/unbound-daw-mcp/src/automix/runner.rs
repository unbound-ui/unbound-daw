use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage, AutoMixTrackStemSummary};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::DspNodeRegistry;

use crate::automix::commands::{
    apply_automix_candidate, build_heuristic_candidate_values, generate_automix_probes,
};
use crate::automix::objective::{
    AutoMixEvalResult, evaluate_project_with_stems, insert_ranked_candidate, is_automix_converged,
    stop_reason_str,
};
use crate::automix::session::{AutoMixSession, AutoMixStopReason, SearchPhase};
use crate::automix::{AUTOMIX_MIN_IMPROVEMENT, AUTOMIX_MIN_STEP_SIZE, MAX_AUTOMIX_STEP_BATCH_SIZE};
use crate::error::McpError;

impl AutoMixSession {
    pub fn step_batch(
        &mut self,
        max_steps: usize,
        registry: &DspNodeRegistry,
    ) -> Result<AutoMixSessionSnapshot, McpError> {
        if max_steps == 0 || max_steps > MAX_AUTOMIX_STEP_BATCH_SIZE {
            return Err(McpError::invalid_field(
                "max_steps",
                format!("max_steps must be within 1..={MAX_AUTOMIX_STEP_BATCH_SIZE}"),
            ));
        }
        if self.stage != AutoMixStage::Optimizing {
            return Err(McpError::PreviewSessionConflict(format!(
                "automix session {} cannot step in stage {:?}",
                self.session_id.get(),
                self.stage
            )));
        }
        for _ in 0..max_steps {
            if self.stage != AutoMixStage::Optimizing || !self.step_once(registry)? {
                break;
            }
        }
        Ok(self.snapshot())
    }

    pub fn run_to_completion(
        &mut self,
        registry: &DspNodeRegistry,
    ) -> Result<AutoMixSessionSnapshot, McpError> {
        while self.stage == AutoMixStage::Optimizing {
            if !self.step_once(registry)? {
                break;
            }
        }
        Ok(self.snapshot())
    }

    fn has_budget(&self, extra_renders: usize) -> bool {
        self.completed_iterations < self.max_iterations
            && (self.elapsed_render_secs + self.single_render_secs * (extra_renders as f64))
                <= self.max_total_render_secs + 1e-9
    }

    fn step_once(&mut self, registry: &DspNodeRegistry) -> Result<bool, McpError> {
        let phase = std::mem::replace(&mut self.phase, SearchPhase::Finished);
        let patience = self.config.as_ref().map_or(1, |c| c.patience);
        let max_iterations = self.max_iterations;

        match phase {
            SearchPhase::Baseline => {
                let all_tracks: BTreeSet<TrackId> = self.active_tracks.iter().copied().collect();
                let init_vals = self.best_values.clone();
                let (eval, stems) = self.evaluate_project_with_stems(
                    &self.base_project.clone(),
                    &init_vals,
                    &all_tracks,
                    &BTreeMap::new(),
                    registry,
                )?;
                self.completed_iterations = 1;
                self.baseline_report = Some(eval.report);
                self.baseline_loss = Some(eval.loss);
                self.baseline_masking_score = eval.total_masking_score;
                self.baseline_masking_findings = eval.masking_findings.clone();
                self.baseline_stems = stems.clone();
                self.best_stems = stems;
                self.current_loss = Some(eval.loss);

                if eval.feasible {
                    self.best_feasible = true;
                    self.best_loss = Some(eval.loss);
                    self.record_feasible_candidate(0, &init_vals, &eval);
                }

                let threshold = self
                    .config
                    .as_ref()
                    .map_or(0.08, |c| c.target_loss_threshold);
                if eval.feasible
                    && is_automix_converged(&eval.report, eval.loss, &self.target, threshold)
                {
                    self.finish_search(AutoMixStopReason::Converged, registry);
                    return Ok(false);
                }

                let remaining = max_iterations.saturating_sub(1);
                let warm_total = if remaining == 0 {
                    0
                } else {
                    ((max_iterations as f64 * 0.25).round() as usize)
                        .max(2)
                        .min(remaining)
                };
                if !self.has_budget(1) {
                    self.finish_budget_exhausted(registry);
                    return Ok(false);
                }
                self.phase = if warm_total > 0 {
                    SearchPhase::WarmStart {
                        stratum: 0,
                        total: warm_total,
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
                if !self.has_budget(1) {
                    self.finish_budget_exhausted(registry);
                    return Ok(false);
                }
                let cand_vals = if stratum == 0 {
                    self.baseline_report.as_ref().map_or_else(
                        || self.best_values.clone(),
                        |base_report| {
                            build_heuristic_candidate_values(
                                &self.space,
                                base_report,
                                &self.baseline_masking_findings,
                                &self.target,
                            )
                        },
                    )
                } else {
                    self.space
                        .iter()
                        .map(|p| {
                            let u = (((stratum as f64) + self.rng.next_unit_f64())
                                / (total as f64))
                                .clamp(0.0, 1.0);
                            p.from_unit(u)
                        })
                        .collect()
                };
                if self.evaluate_candidate(cand_vals, None, registry)? {
                    self.finish_search(AutoMixStopReason::Converged, registry);
                    return Ok(false);
                }
                let next = stratum + 1;
                self.phase = if next < total {
                    SearchPhase::WarmStart {
                        stratum: next,
                        total,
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
            SearchPhase::CoordinateSearch {
                mut dim,
                mut probe_idx,
                mut probes,
                mut round_improved,
            } => loop {
                if !self.has_budget(1) {
                    self.finish_budget_exhausted(registry);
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
                    probes = generate_automix_probes(
                        &self.space[dim],
                        self.best_unit[dim],
                        self.step_size,
                    );
                    probe_idx = 0;
                }
                if probe_idx >= probes.len() {
                    dim += 1;
                    probe_idx = 0;
                    probes.clear();
                    continue;
                }
                let (_, probe_val) = probes[probe_idx];
                probe_idx += 1;

                let mut cand_vals = self.best_values.clone();
                cand_vals[dim] = probe_val;
                let prev_best = self.best_loss.unwrap_or(f64::INFINITY);
                let prev_feasible = self.best_feasible;
                let affected = self.space[dim].affected_tracks.clone();
                let converged = self.evaluate_candidate(cand_vals, Some(&affected), registry)?;
                if (!prev_feasible && self.best_feasible)
                    || (self.best_feasible
                        && self.best_loss.unwrap_or(f64::INFINITY) + AUTOMIX_MIN_IMPROVEMENT
                            < prev_best)
                {
                    round_improved = true;
                }
                if converged {
                    self.finish_search(AutoMixStopReason::Converged, registry);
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
                if !self.has_budget(1) {
                    self.finish_budget_exhausted(registry);
                    return Ok(false);
                }
                let cand_vals: Vec<f64> = self
                    .space
                    .iter()
                    .enumerate()
                    .map(|(dim, p)| {
                        let delta = (2.0 * self.rng.next_unit_f64() - 1.0) * self.step_size;
                        p.from_unit((self.best_unit[dim] + delta).clamp(0.0, 1.0))
                    })
                    .collect();
                let prev_best = self.best_loss.unwrap_or(f64::INFINITY);
                let prev_feasible = self.best_feasible;
                if self.evaluate_candidate(cand_vals, None, registry)? {
                    self.finish_search(AutoMixStopReason::Converged, registry);
                    return Ok(false);
                }
                if (!prev_feasible && self.best_feasible)
                    || (self.best_feasible
                        && self.best_loss.unwrap_or(f64::INFINITY) + AUTOMIX_MIN_IMPROVEMENT
                            < prev_best)
                {
                    self.no_improve_rounds = 0;
                } else if self.no_improve_rounds >= patience
                    || self.step_size < AUTOMIX_MIN_STEP_SIZE
                {
                    let reason = if self.best_feasible {
                        AutoMixStopReason::Stagnated
                    } else {
                        AutoMixStopReason::NoFeasibleCandidate
                    };
                    self.finish_search(reason, registry);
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
        candidate_values: Vec<f64>,
        changed_tracks_hint: Option<&BTreeSet<TrackId>>,
        registry: &DspNodeRegistry,
    ) -> Result<bool, McpError> {
        let candidate_project = Arc::new(apply_automix_candidate(
            &self.base_project,
            &self.space,
            &candidate_values,
            registry,
        )?);
        let dirty_tracks: BTreeSet<TrackId> = match changed_tracks_hint {
            Some(hint) => hint.clone(),
            None => self.active_tracks.iter().copied().collect(),
        };
        let cache = self.best_stems.clone();
        let (eval, stems) = self.evaluate_project_with_stems(
            &candidate_project,
            &candidate_values,
            &dirty_tracks,
            &cache,
            registry,
        )?;
        let iteration = self.completed_iterations;
        self.completed_iterations += 1;
        self.current_loss = Some(eval.loss);

        let accepted = if !eval.feasible {
            false
        } else if !self.best_feasible {
            true
        } else {
            eval.loss + AUTOMIX_MIN_IMPROVEMENT < self.best_loss.unwrap_or(f64::INFINITY)
        };

        if eval.feasible {
            self.record_feasible_candidate(iteration, &candidate_values, &eval);
        }
        if accepted {
            self.best_feasible = true;
            self.best_loss = Some(eval.loss);
            self.best_unit = self
                .space
                .iter()
                .zip(candidate_values.iter())
                .map(|(p, &v)| p.to_unit(v))
                .collect();
            self.best_values = candidate_values;
            self.best_stems = stems;
        }
        let threshold = self
            .config
            .as_ref()
            .map_or(0.08, |c| c.target_loss_threshold);
        Ok(eval.feasible && is_automix_converged(&eval.report, eval.loss, &self.target, threshold))
    }

    fn evaluate_project_with_stems(
        &mut self,
        project: &Arc<Project>,
        values: &[f64],
        dirty_tracks: &BTreeSet<TrackId>,
        cached_stems: &BTreeMap<TrackId, AutoMixTrackStemSummary>,
        registry: &DspNodeRegistry,
    ) -> Result<
        (
            AutoMixEvalResult,
            BTreeMap<TrackId, AutoMixTrackStemSummary>,
        ),
        McpError,
    > {
        let cfg = self
            .config
            .as_ref()
            .ok_or_else(|| McpError::Internal("missing automix session config".to_string()))?;
        evaluate_project_with_stems(
            project,
            &self.active_tracks,
            &self.space,
            values,
            dirty_tracks,
            cached_stems,
            &self.target,
            &self.merged_policy,
            cfg.sample_rate,
            cfg.render_seed,
            self.sample_start,
            self.sample_end,
            self.single_render_secs,
            &mut self.elapsed_render_secs,
            self.max_total_render_secs,
            registry,
        )
    }

    fn record_feasible_candidate(
        &mut self,
        iteration: usize,
        values: &[f64],
        eval: &AutoMixEvalResult,
    ) {
        let baseline_loss = self.baseline_loss.unwrap_or(eval.loss);
        insert_ranked_candidate(
            &mut self.candidates,
            &self.space,
            iteration,
            values,
            eval,
            baseline_loss,
            self.baseline_masking_score,
        );
    }

    fn finish_budget_exhausted(&mut self, registry: &DspNodeRegistry) {
        let reason = if self.best_feasible {
            AutoMixStopReason::BudgetExhausted
        } else {
            AutoMixStopReason::NoFeasibleCandidate
        };
        self.finish_search(reason, registry);
    }

    fn finish_search(&mut self, reason: AutoMixStopReason, registry: &DspNodeRegistry) {
        self.phase = SearchPhase::Finished;
        self.stop_reason = Some(stop_reason_str(reason).to_string());

        let converged = reason == AutoMixStopReason::Converged;
        let has_feasible = !self.candidates.is_empty();
        let rollback_on_nc = self
            .config
            .as_ref()
            .is_none_or(|c| c.rollback_on_non_convergence);
        let should_review = has_feasible && (converged || !rollback_on_nc);

        if should_review {
            self.stage = AutoMixStage::ReadyForReview;
            self.selected_candidate_index = 0;
            self.diff_overlay = self
                .build_candidate_diff_overlay(0, None, None, registry)
                .ok();
        } else {
            self.stage = AutoMixStage::RolledBack;
            self.diff_overlay = None;
        }
    }
}
