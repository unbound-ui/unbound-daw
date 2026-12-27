use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{AcousticGatePolicy, DetailedAcousticReport};
use unbound_daw_core::automix::{
    AutoMixCandidateView, AutoMixMaskingFinding, AutoMixProgress, AutoMixSessionSnapshot,
    AutoMixStage, AutoMixTarget, AutoMixTrackStemSummary,
};
use unbound_daw_core::bus::Command;
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::{AutoMixSessionId, PreviewSessionId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, RenderSeed};

use crate::automix::commands::{apply_automix_candidate, build_automix_commands};
use crate::automix::objective::{merge_automix_policy, validate_automix_config};
use crate::automix::space::{AutoMixParam, AutoMixSpaceOptions, extract_automix_space};
use crate::automix::{AUTOMIX_INITIAL_STEP_SIZE, DEFAULT_AUTOMIX_SINGLE_RENDER_MAX_SECS};
use crate::error::McpError;
use crate::optimizer::search::SplitMix64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoMixStopReason {
    Converged,
    BudgetExhausted,
    Stagnated,
    NoFeasibleCandidate,
}

#[derive(Debug, Clone)]
pub struct AutoMixSessionConfig {
    pub target: AutoMixTarget,
    pub track_ids: Option<Vec<TrackId>>,
    pub locked_track_ids: Vec<TrackId>,
    pub options: AutoMixSpaceOptions,
    pub sample_rate: SampleRate,
    pub render_seed: RenderSeed,
    pub optimizer_seed: u64,
    pub tick_range: TickRange,
    pub max_iterations: usize,
    pub max_total_render_secs: f64,
    pub target_loss_threshold: f64,
    pub patience: usize,
    pub policy: AcousticGatePolicy,
    pub rollback_on_non_convergence: bool,
}

#[derive(Debug, Clone)]
pub(super) enum SearchPhase {
    Baseline,
    WarmStart {
        stratum: usize,
        total: usize,
    },
    CoordinateSearch {
        dim: usize,
        probe_idx: usize,
        probes: Vec<(f64, f64)>,
        round_improved: bool,
    },
    RandomPerturbation,
    Finished,
}

#[derive(Debug, Clone)]
pub struct AutoMixSession {
    pub(super) session_id: AutoMixSessionId,
    pub(super) base_revision: ProjectRevision,
    pub(super) base_project: Arc<Project>,
    pub(super) stage: AutoMixStage,
    pub(super) target: AutoMixTarget,
    pub(super) active_slot: Option<PreviewSlot>,
    pub(super) preview_session_id: Option<PreviewSessionId>,
    pub(super) config: Option<AutoMixSessionConfig>,
    pub(super) merged_policy: AcousticGatePolicy,
    pub(super) sample_start: SampleFrame,
    pub(super) sample_end: SampleFrame,
    pub(super) single_render_secs: f64,
    pub(super) active_tracks: Vec<TrackId>,
    pub(super) space: Vec<AutoMixParam>,
    pub(super) rng: SplitMix64,
    pub(super) phase: SearchPhase,
    pub(super) step_size: f64,
    pub(super) no_improve_rounds: usize,
    pub(super) completed_iterations: usize,
    pub(super) max_iterations: usize,
    pub(super) elapsed_render_secs: f64,
    pub(super) max_total_render_secs: f64,
    pub(super) baseline_report: Option<DetailedAcousticReport>,
    pub(super) baseline_loss: Option<f64>,
    pub(super) baseline_masking_score: f64,
    pub(super) baseline_masking_findings: Vec<AutoMixMaskingFinding>,
    pub(super) baseline_stems: BTreeMap<TrackId, AutoMixTrackStemSummary>,
    pub(super) current_loss: Option<f64>,
    pub(super) best_feasible: bool,
    pub(super) best_loss: Option<f64>,
    pub(super) best_unit: Vec<f64>,
    pub(super) best_values: Vec<f64>,
    pub(super) best_stems: BTreeMap<TrackId, AutoMixTrackStemSummary>,
    pub(super) candidates: Vec<(AutoMixCandidateView, Vec<f64>)>,
    pub(super) selected_candidate_index: usize,
    pub(super) diff_overlay: Option<DiffOverlaySnapshot>,
    pub(super) stop_reason: Option<String>,
    pub(super) error_code: Option<String>,
    pub(super) error_message: Option<String>,
    pub(super) applied_revision: Option<ProjectRevision>,
    pub(super) rolled_back_to_revision: Option<ProjectRevision>,
}

impl AutoMixSession {
    pub fn start(
        session_id: AutoMixSessionId,
        base_project: Arc<Project>,
        config: AutoMixSessionConfig,
        registry: &DspNodeRegistry,
    ) -> Result<Self, McpError> {
        validate_automix_config(&config)?;
        let merged_policy = merge_automix_policy(&config.policy, &config.target);
        merged_policy.validate()?;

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
        let single_render_secs = (frame_count as f64) / f64::from(config.sample_rate.get());
        let single_limit = DEFAULT_AUTOMIX_SINGLE_RENDER_MAX_SECS.min(config.max_total_render_secs);
        if single_render_secs > single_limit {
            return Err(McpError::TelemetryInvalid(format!(
                "single render duration {single_render_secs:.3}s exceeds limit {single_limit:.3}s"
            )));
        }

        let (active_tracks, space) = extract_automix_space(
            &base_project,
            config.track_ids.as_deref(),
            &config.locked_track_ids,
            &config.target.track_roles,
            config.options,
            registry,
        )?;
        let initial_values: Vec<f64> = space.iter().map(|p| p.initial).collect();
        let initial_unit: Vec<f64> = space.iter().map(|p| p.to_unit(p.initial)).collect();

        Ok(Self {
            session_id,
            base_revision: base_project.revision,
            base_project,
            stage: AutoMixStage::Optimizing,
            target: config.target.clone(),
            active_slot: None,
            preview_session_id: None,
            max_iterations: config.max_iterations,
            max_total_render_secs: config.max_total_render_secs,
            rng: SplitMix64::new(config.optimizer_seed),
            config: Some(config),
            merged_policy,
            sample_start: sample_range.start(),
            sample_end: sample_range.end(),
            single_render_secs,
            active_tracks,
            space,
            phase: SearchPhase::Baseline,
            step_size: AUTOMIX_INITIAL_STEP_SIZE,
            no_improve_rounds: 0,
            completed_iterations: 0,
            elapsed_render_secs: 0.0,
            baseline_report: None,
            baseline_loss: None,
            baseline_masking_score: 0.0,
            baseline_masking_findings: Vec::new(),
            baseline_stems: BTreeMap::new(),
            current_loss: None,
            best_feasible: false,
            best_loss: None,
            best_unit: initial_unit,
            best_values: initial_values,
            best_stems: BTreeMap::new(),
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
        session_id: AutoMixSessionId,
        base_project: Arc<Project>,
        target: AutoMixTarget,
        max_iterations: usize,
        max_total_render_secs: f64,
        error_code: impl Into<String>,
        error_message: impl Into<String>,
    ) -> Self {
        Self {
            session_id,
            base_revision: base_project.revision,
            base_project,
            stage: AutoMixStage::Failed,
            target,
            active_slot: None,
            preview_session_id: None,
            config: None,
            merged_policy: AcousticGatePolicy::clean_mix(),
            sample_start: SampleFrame::new(0),
            sample_end: SampleFrame::new(0),
            single_render_secs: 0.0,
            active_tracks: Vec::new(),
            space: Vec::new(),
            rng: SplitMix64::new(0),
            phase: SearchPhase::Finished,
            step_size: AUTOMIX_INITIAL_STEP_SIZE,
            no_improve_rounds: 0,
            completed_iterations: 0,
            max_iterations,
            elapsed_render_secs: 0.0,
            max_total_render_secs,
            baseline_report: None,
            baseline_loss: None,
            baseline_masking_score: 0.0,
            baseline_masking_findings: Vec::new(),
            baseline_stems: BTreeMap::new(),
            current_loss: None,
            best_feasible: false,
            best_loss: None,
            best_unit: Vec::new(),
            best_values: Vec::new(),
            best_stems: BTreeMap::new(),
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

    pub const fn session_id(&self) -> AutoMixSessionId {
        self.session_id
    }

    pub const fn base_revision(&self) -> ProjectRevision {
        self.base_revision
    }

    pub const fn stage(&self) -> AutoMixStage {
        self.stage
    }

    pub const fn is_active(&self) -> bool {
        matches!(
            self.stage,
            AutoMixStage::AnalyzingStems
                | AutoMixStage::Optimizing
                | AutoMixStage::ReadyForReview
                | AutoMixStage::PreviewingCandidate
        )
    }

    pub fn config(&self) -> Option<&AutoMixSessionConfig> {
        self.config.as_ref()
    }

    pub const fn selected_candidate_index(&self) -> usize {
        self.selected_candidate_index
    }

    pub fn candidate_count(&self) -> usize {
        self.candidates.len()
    }

    pub fn candidate(&self, index: usize) -> Option<&AutoMixCandidateView> {
        self.candidates.get(index).map(|(view, _)| view)
    }

    pub const fn applied_revision(&self) -> Option<ProjectRevision> {
        self.applied_revision
    }

    pub fn candidate_commands(&self, candidate_index: usize) -> Result<Vec<Command>, McpError> {
        let (_, values) = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        build_automix_commands(&self.base_project, &self.space, values)
    }

    pub fn build_candidate_diff_overlay(
        &self,
        candidate_index: usize,
        preview_session_id: Option<PreviewSessionId>,
        preview_slot: Option<PreviewSlot>,
        registry: &DspNodeRegistry,
    ) -> Result<DiffOverlaySnapshot, McpError> {
        let (_, values) = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        let projected = apply_automix_candidate(&self.base_project, &self.space, values, registry)?;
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
        active_slot: Option<PreviewSlot>,
        diff_overlay: Option<DiffOverlaySnapshot>,
    ) {
        self.preview_session_id = preview_session_id;
        self.active_slot = active_slot;
        self.diff_overlay = diff_overlay;
    }

    pub fn set_preview_state(
        &mut self,
        slot: PreviewSlot,
        candidate_index: usize,
        preview_session_id: Option<PreviewSessionId>,
        diff_overlay: Option<DiffOverlaySnapshot>,
    ) {
        self.stage = AutoMixStage::PreviewingCandidate;
        self.active_slot = Some(slot);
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
        self.stage = AutoMixStage::Applied;
        self.selected_candidate_index = candidate_index;
        self.active_slot = None;
        self.preview_session_id = None;
        self.applied_revision = Some(applied_revision);
        self.diff_overlay = diff_overlay;
    }

    pub fn mark_rolled_back(&mut self, rolled_back_to_revision: Option<ProjectRevision>) {
        self.stage = AutoMixStage::RolledBack;
        self.active_slot = None;
        self.preview_session_id = None;
        self.diff_overlay = None;
        self.rolled_back_to_revision = rolled_back_to_revision;
    }

    pub fn snapshot(&self) -> AutoMixSessionSnapshot {
        let best_candidate = self.candidates.first().map(|(v, _)| v.clone());
        let best_confidence = best_candidate.as_ref().map(|c| c.confidence);
        AutoMixSessionSnapshot {
            session_id: self.session_id,
            base_revision: self.base_revision,
            stage: self.stage,
            target: self.target.clone(),
            active_slot: self.active_slot,
            preview_session_id: self.preview_session_id,
            progress: AutoMixProgress {
                completed_iterations: self.completed_iterations,
                max_iterations: self.max_iterations,
                elapsed_render_secs: self.elapsed_render_secs,
                max_total_render_secs: self.max_total_render_secs,
                current_loss: self.current_loss,
                best_loss: self.best_loss,
                best_confidence,
            },
            baseline_report: self.baseline_report,
            baseline_masking_findings: self.baseline_masking_findings.clone(),
            track_stems: self.baseline_stems.values().cloned().collect(),
            best_candidate,
            candidates: self.candidates.iter().map(|(v, _)| v.clone()).collect(),
            diff_overlay: self.diff_overlay.clone(),
            stop_reason: self.stop_reason.clone(),
            error_code: self.error_code.clone(),
            error_message: self.error_message.clone(),
            applied_revision: self.applied_revision,
            rolled_back_to_revision: self.rolled_back_to_revision,
        }
    }
}
