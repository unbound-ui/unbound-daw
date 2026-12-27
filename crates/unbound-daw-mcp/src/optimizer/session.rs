use std::path::PathBuf;
use std::sync::Arc;

use unbound_daw_core::acoustic::{AcousticGatePolicy, GateVerdictStatus};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta,
};
use unbound_daw_core::bus::Command;
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::{PatchNodeId, PreviewSessionId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{ParamKey, ParamValue};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, TickRange};
use unbound_daw_dsp::{
    DspNodeRegistry, ReferenceWavImportConfig, RenderSeed, import_reference_wav,
};

use crate::error::McpError;
use crate::optimizer::features::{FeatureWeights, TargetAcousticFeatures};
use crate::optimizer::search::{
    OptimizableParam, SplitMix64, apply_candidate_to_project, extract_param_space,
};
use crate::optimizer::{
    DEFAULT_SINGLE_RENDER_MAX_SECS, INITIAL_STEP_SIZE, MIN_IMPROVEMENT, MIN_STEP_SIZE,
    OptimizationConfig, OptimizationStopReason, evaluate_snapshot, generate_dimension_probes,
    validate_config,
};

pub const MAX_SESSION_CANDIDATES: usize = 3;
pub const DEFAULT_STEP_BATCH_SIZE: usize = 4;
pub const MAX_STEP_BATCH_SIZE: usize = 32;

pub fn compute_candidate_confidence(distance: f64, gate_status: GateVerdictStatus) -> f64 {
    let gate_factor = match gate_status {
        GateVerdictStatus::Pass => 1.0,
        GateVerdictStatus::Warning => 0.85,
        GateVerdictStatus::Fail => 0.0,
    };
    if !distance.is_finite() || distance < 0.0 || gate_factor == 0.0 {
        return 0.0;
    }
    ((1.0 / (1.0 + distance)) * gate_factor).clamp(0.0, 1.0)
}

#[derive(Debug, Clone)]
pub enum AudioToPatchInputSource {
    ReferenceWavPath {
        path: PathBuf,
        import_config: ReferenceWavImportConfig,
    },
    TargetFeatures(TargetAcousticFeatures),
}

#[derive(Debug, Clone)]
pub struct AudioToPatchSessionConfig {
    pub track_id: TrackId,
    pub node_ids: Option<Vec<PatchNodeId>>,
    pub param_keys: Option<Vec<String>>,
    pub input_source: AudioToPatchInputSource,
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
    pub rollback_on_non_convergence: bool,
}

#[derive(Debug, Clone)]
enum SearchPhase {
    Baseline,
    WarmStart {
        stratum: usize,
        total: usize,
    },
    CoordinateSearch {
        dim: usize,
        probe_idx: usize,
        probes: Vec<(f64, ParamValue)>,
        round_improved: bool,
    },
    RandomPerturbation,
    Finished,
}

#[derive(Debug, Clone)]
pub struct AudioToPatchSession {
    session_id: AudioToPatchSessionId,
    track_id: TrackId,
    base_revision: ProjectRevision,
    base_project: Arc<Project>,
    stage: AudioToPatchStage,
    preview_mode: AudioToPatchPreviewMode,
    preview_session_id: Option<PreviewSessionId>,
    reference: Option<ReferenceAudioMeta>,
    reference_mono_samples: Option<Vec<f32>>,
    config: Option<OptimizationConfig>,
    rollback_on_non_convergence: bool,
    sample_start: SampleFrame,
    sample_end: SampleFrame,
    single_render_secs: f64,
    space: Vec<OptimizableParam>,
    rng: SplitMix64,
    phase: SearchPhase,
    step_size: f64,
    no_improve_rounds: usize,
    completed_iterations: usize,
    max_iterations: usize,
    elapsed_render_secs: f64,
    max_total_render_secs: f64,
    baseline_distance: Option<f64>,
    current_distance: Option<f64>,
    best_feasible: bool,
    best_distance: Option<f64>,
    best_unit: Vec<f64>,
    best_values: Vec<ParamValue>,
    candidates: Vec<AudioToPatchCandidateView>,
    selected_candidate_index: usize,
    diff_overlay: Option<DiffOverlaySnapshot>,
    stop_reason: Option<String>,
    error_code: Option<String>,
    error_message: Option<String>,
    applied_revision: Option<ProjectRevision>,
    rolled_back_to_revision: Option<ProjectRevision>,
}

impl AudioToPatchSession {
    pub fn start(
        session_id: AudioToPatchSessionId,
        base_project: Arc<Project>,
        session_config: AudioToPatchSessionConfig,
        registry: &DspNodeRegistry,
    ) -> Result<Self, McpError> {
        let base_revision = base_project.revision;
        let (reference, reference_mono_samples, target_features) = match session_config.input_source
        {
            AudioToPatchInputSource::ReferenceWavPath {
                path,
                mut import_config,
            } => {
                import_config.target_sample_rate = session_config.sample_rate;
                let imported = import_reference_wav(&path, &import_config).map_err(|err| {
                    McpError::TelemetryInvalid(format!("[{}] {err}", err.machine_code()))
                })?;
                let target = TargetAcousticFeatures::from_report(&imported.meta.detailed_report);
                (Some(imported.meta), Some(imported.mono_samples), target)
            }
            AudioToPatchInputSource::TargetFeatures(target) => (None, None, target),
        };

        let opt_config = OptimizationConfig {
            track_id: session_config.track_id,
            node_ids: session_config.node_ids,
            param_keys: session_config.param_keys,
            target_features,
            weights: session_config.weights,
            sample_rate: session_config.sample_rate,
            render_seed: session_config.render_seed,
            optimizer_seed: session_config.optimizer_seed,
            tick_range: session_config.tick_range,
            max_iterations: session_config.max_iterations,
            max_total_render_secs: session_config.max_total_render_secs,
            target_distance_threshold: session_config.target_distance_threshold,
            patience: session_config.patience,
            policy: session_config.policy,
        };

        validate_config(&opt_config)?;

        let sample_range = base_project.timebase.tick_range_to_sample_range(
            opt_config.tick_range,
            opt_config.sample_rate,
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
        let single_render_secs = (frame_count as f64) / f64::from(opt_config.sample_rate.get());
        let single_limit = DEFAULT_SINGLE_RENDER_MAX_SECS.min(opt_config.max_total_render_secs);
        if single_render_secs > single_limit {
            return Err(McpError::TelemetryInvalid(format!(
                "single render duration {single_render_secs:.3}s exceeds limit {single_limit:.3}s"
            )));
        }

        let space = extract_param_space(
            &base_project,
            opt_config.track_id,
            opt_config.node_ids.as_deref(),
            opt_config.param_keys.as_deref(),
            registry,
        )?;

        let initial_values: Vec<ParamValue> = space.iter().map(|p| p.initial.clone()).collect();
        let initial_unit: Vec<f64> = space.iter().map(|p| p.domain.to_unit(&p.initial)).collect();

        Ok(Self {
            session_id,
            track_id: opt_config.track_id,
            base_revision,
            base_project,
            stage: AudioToPatchStage::Optimizing,
            preview_mode: AudioToPatchPreviewMode::OriginalPatch,
            preview_session_id: None,
            reference,
            reference_mono_samples,
            max_iterations: opt_config.max_iterations,
            max_total_render_secs: opt_config.max_total_render_secs,
            rng: SplitMix64::new(opt_config.optimizer_seed),
            config: Some(opt_config),
            rollback_on_non_convergence: session_config.rollback_on_non_convergence,
            sample_start: sample_range.start(),
            sample_end: sample_range.end(),
            single_render_secs,
            space,
            phase: SearchPhase::Baseline,
            step_size: INITIAL_STEP_SIZE,
            no_improve_rounds: 0,
            completed_iterations: 0,
            elapsed_render_secs: 0.0,
            baseline_distance: None,
            current_distance: None,
            best_feasible: false,
            best_distance: None,
            best_unit: initial_unit,
            best_values: initial_values,
            candidates: Vec::new(),
            selected_candidate_index: 0,
            diff_overlay: None,
            stop_reason: None,
            error_code: None,
            error_message: None,
            applied_revision: None,
            rolled_back_to_revision: None,
        })
    }

    pub fn failed(
        session_id: AudioToPatchSessionId,
        track_id: TrackId,
        base_project: Arc<Project>,
        max_iterations: usize,
        max_total_render_secs: f64,
        error_code: impl Into<String>,
        error_message: impl Into<String>,
    ) -> Self {
        let base_revision = base_project.revision;
        Self {
            session_id,
            track_id,
            base_revision,
            base_project,
            stage: AudioToPatchStage::Failed,
            preview_mode: AudioToPatchPreviewMode::OriginalPatch,
            preview_session_id: None,
            reference: None,
            reference_mono_samples: None,
            config: None,
            rollback_on_non_convergence: true,
            sample_start: SampleFrame::new(0),
            sample_end: SampleFrame::new(0),
            single_render_secs: 0.0,
            space: Vec::new(),
            rng: SplitMix64::new(0),
            phase: SearchPhase::Finished,
            step_size: INITIAL_STEP_SIZE,
            no_improve_rounds: 0,
            completed_iterations: 0,
            max_iterations,
            elapsed_render_secs: 0.0,
            max_total_render_secs,
            baseline_distance: None,
            current_distance: None,
            best_feasible: false,
            best_distance: None,
            best_unit: Vec::new(),
            best_values: Vec::new(),
            candidates: Vec::new(),
            selected_candidate_index: 0,
            diff_overlay: None,
            stop_reason: None,
            error_code: Some(error_code.into()),
            error_message: Some(error_message.into()),
            applied_revision: None,
            rolled_back_to_revision: None,
        }
    }

    pub const fn session_id(&self) -> AudioToPatchSessionId {
        self.session_id
    }

    pub const fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub const fn base_revision(&self) -> ProjectRevision {
        self.base_revision
    }

    pub fn base_project(&self) -> &Arc<Project> {
        &self.base_project
    }

    pub const fn stage(&self) -> AudioToPatchStage {
        self.stage
    }

    pub const fn is_active(&self) -> bool {
        matches!(
            self.stage,
            AudioToPatchStage::AnalyzingReference
                | AudioToPatchStage::Optimizing
                | AudioToPatchStage::ReadyForReview
                | AudioToPatchStage::PreviewingCandidate
        )
    }

    pub const fn has_reference_audio(&self) -> bool {
        self.reference.is_some()
    }

    pub fn reference_mono_samples(&self) -> Option<&[f32]> {
        self.reference_mono_samples.as_deref()
    }

    pub fn config(&self) -> Option<&OptimizationConfig> {
        self.config.as_ref()
    }

    pub const fn selected_candidate_index(&self) -> usize {
        self.selected_candidate_index
    }

    pub fn candidate_count(&self) -> usize {
        self.candidates.len()
    }

    pub fn candidate(&self, index: usize) -> Option<&AudioToPatchCandidateView> {
        self.candidates.get(index)
    }

    pub const fn applied_revision(&self) -> Option<ProjectRevision> {
        self.applied_revision
    }

    pub fn candidate_commands(&self, candidate_index: usize) -> Result<Vec<Command>, McpError> {
        let candidate = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        let mut commands = Vec::with_capacity(candidate.param_changes.len());
        for change in &candidate.param_changes {
            let key = ParamKey::new(change.param_key.clone())?;
            commands.push(Command::SetPatchNodeParam {
                track_id: self.track_id,
                node_id: change.node_id,
                key,
                value: change.after.clone(),
            });
        }
        Ok(commands)
    }

    pub fn build_candidate_diff_overlay(
        &self,
        candidate_index: usize,
        preview_session_id: Option<PreviewSessionId>,
        preview_slot: Option<unbound_daw_core::preview::PreviewSlot>,
    ) -> Result<DiffOverlaySnapshot, McpError> {
        let candidate = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        let mut projected = (*self.base_project).clone();
        if let Some(track) = projected.tracks.get_mut(&self.track_id) {
            for change in &candidate.param_changes {
                if let Some(node) = track.patch.nodes.get_mut(&change.node_id) {
                    let key = ParamKey::new(change.param_key.clone())?;
                    node.params.insert(key, change.after.clone());
                }
            }
        }
        Ok(build_diff_overlay_snapshot(
            &self.base_project,
            &projected,
            preview_session_id,
            preview_slot,
        ))
    }

    pub fn sync_review_overlay(
        &mut self,
        preview_session_id: Option<PreviewSessionId>,
        diff_overlay: Option<DiffOverlaySnapshot>,
    ) {
        self.preview_session_id = preview_session_id;
        self.diff_overlay = diff_overlay;
    }

    pub fn set_preview_state(
        &mut self,
        preview_mode: AudioToPatchPreviewMode,
        candidate_index: usize,
        preview_session_id: Option<PreviewSessionId>,
        diff_overlay: Option<DiffOverlaySnapshot>,
    ) {
        self.stage = AudioToPatchStage::PreviewingCandidate;
        self.preview_mode = preview_mode;
        self.selected_candidate_index = candidate_index;
        self.preview_session_id = preview_session_id;
        self.diff_overlay = diff_overlay;
    }

    pub fn mark_applied(
        &mut self,
        applied_revision: ProjectRevision,
        candidate_index: usize,
        diff_overlay: Option<DiffOverlaySnapshot>,
    ) {
        self.stage = AudioToPatchStage::Applied;
        self.selected_candidate_index = candidate_index;
        self.preview_session_id = None;
        self.applied_revision = Some(applied_revision);
        self.diff_overlay = diff_overlay;
    }

    pub fn mark_rolled_back(&mut self, rolled_back_to_revision: Option<ProjectRevision>) {
        self.stage = AudioToPatchStage::RolledBack;
        self.preview_session_id = None;
        self.diff_overlay = None;
        self.rolled_back_to_revision = rolled_back_to_revision;
    }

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

    fn record_feasible_candidate(
        &mut self,
        iteration: usize,
        values: &[ParamValue],
        eval: &crate::optimizer::EvalResult,
    ) {
        let baseline_distance = self.baseline_distance.unwrap_or(eval.distance);
        let improvement_ratio =
            ((baseline_distance - eval.distance) / baseline_distance.max(1e-9)).clamp(-1.0, 1.0);
        let confidence = compute_candidate_confidence(eval.distance, eval.verdict.status);
        let mut param_changes = Vec::new();
        for (param, after) in self.space.iter().zip(values.iter()) {
            if after != &param.initial {
                param_changes.push(AudioToPatchParamDelta {
                    node_id: param.node_id,
                    param_key: param.key.as_str().to_string(),
                    before: param.initial.clone(),
                    after: after.clone(),
                });
            }
        }

        let candidate = AudioToPatchCandidateView {
            candidate_index: 0,
            iteration,
            distance: eval.distance,
            baseline_distance,
            improvement_ratio,
            confidence,
            gate_status: eval.verdict.status,
            feasible: eval.feasible,
            param_changes,
            reference_band_levels: Vec::new(),
            candidate_band_levels: Vec::new(),
            pitch_match_pct: None,
            brightness_match_pct: None,
            loudness_match_pct: None,
            report: eval.report,
            verdict: eval.verdict.clone(),
        };

        if let Some(existing) = self
            .candidates
            .iter_mut()
            .find(|c| c.param_changes == candidate.param_changes)
        {
            if candidate.distance < existing.distance
                || (candidate.distance == existing.distance
                    && candidate.iteration < existing.iteration)
            {
                *existing = candidate;
            }
        } else {
            self.candidates.push(candidate);
        }

        self.candidates.sort_by(|a, b| {
            b.feasible
                .cmp(&a.feasible)
                .then_with(|| a.distance.total_cmp(&b.distance))
                .then_with(|| a.iteration.cmp(&b.iteration))
        });
        self.candidates.truncate(MAX_SESSION_CANDIDATES);
        for (idx, item) in self.candidates.iter_mut().enumerate() {
            item.candidate_index = idx;
        }
    }

    fn finish_search(&mut self, stop_reason: OptimizationStopReason) {
        self.phase = SearchPhase::Finished;
        self.stop_reason = Some(stop_reason_str(stop_reason).to_string());

        let converged = stop_reason == OptimizationStopReason::Converged;
        let has_feasible = !self.candidates.is_empty();
        let should_review = has_feasible && (converged || !self.rollback_on_non_convergence);

        if should_review {
            self.stage = AudioToPatchStage::ReadyForReview;
            self.selected_candidate_index = 0;
            self.diff_overlay = self.build_candidate_diff_overlay(0, None, None).ok();
        } else {
            self.stage = AudioToPatchStage::RolledBack;
            self.diff_overlay = None;
        }
    }

    pub fn snapshot(&self) -> AudioToPatchSessionSnapshot {
        let best_candidate = self.candidates.first().cloned();
        let best_confidence = best_candidate.as_ref().map(|c| c.confidence);
        let progress = AudioToPatchProgress {
            completed_iterations: self.completed_iterations,
            max_iterations: self.max_iterations,
            elapsed_render_secs: self.elapsed_render_secs,
            max_total_render_secs: self.max_total_render_secs,
            current_distance: self.current_distance,
            best_distance: self.best_distance,
            best_confidence,
        };
        AudioToPatchSessionSnapshot {
            session_id: self.session_id,
            track_id: self.track_id,
            base_revision: self.base_revision,
            stage: self.stage,
            preview_mode: self.preview_mode,
            preview_session_id: self.preview_session_id,
            reference: self.reference.clone(),
            progress,
            best_candidate,
            candidates: self.candidates.clone(),
            diff_overlay: self.diff_overlay.clone(),
            stop_reason: self.stop_reason.clone(),
            error_code: self.error_code.clone(),
            error_message: self.error_message.clone(),
            applied_revision: self.applied_revision,
            rolled_back_to_revision: self.rolled_back_to_revision,
        }
    }
}

fn stop_reason_str(reason: OptimizationStopReason) -> &'static str {
    match reason {
        OptimizationStopReason::Converged => "converged",
        OptimizationStopReason::BudgetExhausted => "budget_exhausted",
        OptimizationStopReason::Stagnated => "stagnated",
        OptimizationStopReason::NoFeasibleCandidate => "no_feasible_candidate",
    }
}
