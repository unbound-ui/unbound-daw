use std::path::PathBuf;
use std::sync::Arc;

use unbound_daw_core::acoustic::AcousticGatePolicy;
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchPreviewMode, AudioToPatchSessionId, AudioToPatchStage,
    ReferenceAudioMeta,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{PatchNodeId, PreviewSessionId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::ParamValue;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, TickRange};
use unbound_daw_dsp::{
    DspNodeRegistry, ReferenceWavImportConfig, RenderSeed, import_reference_wav,
};

use crate::error::McpError;
use crate::optimizer::features::{FeatureWeights, TargetAcousticFeatures};
use crate::optimizer::search::{OptimizableParam, SplitMix64, extract_param_space};
use crate::optimizer::{
    DEFAULT_SINGLE_RENDER_MAX_SECS, INITIAL_STEP_SIZE, OptimizationConfig, validate_config,
};

pub const MAX_SESSION_CANDIDATES: usize = 3;
pub const DEFAULT_STEP_BATCH_SIZE: usize = 4;
pub const MAX_STEP_BATCH_SIZE: usize = 32;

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
pub(super) enum SearchPhase {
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
    pub(super) session_id: AudioToPatchSessionId,
    pub(super) track_id: TrackId,
    pub(super) base_revision: ProjectRevision,
    pub(super) base_project: Arc<Project>,
    pub(super) stage: AudioToPatchStage,
    pub(super) preview_mode: AudioToPatchPreviewMode,
    pub(super) preview_session_id: Option<PreviewSessionId>,
    pub(super) reference: Option<ReferenceAudioMeta>,
    pub(super) reference_mono_samples: Option<Vec<f32>>,
    pub(super) config: Option<OptimizationConfig>,
    pub(super) rollback_on_non_convergence: bool,
    pub(super) sample_start: SampleFrame,
    pub(super) sample_end: SampleFrame,
    pub(super) single_render_secs: f64,
    pub(super) space: Vec<OptimizableParam>,
    pub(super) rng: SplitMix64,
    pub(super) phase: SearchPhase,
    pub(super) step_size: f64,
    pub(super) no_improve_rounds: usize,
    pub(super) completed_iterations: usize,
    pub(super) max_iterations: usize,
    pub(super) elapsed_render_secs: f64,
    pub(super) max_total_render_secs: f64,
    pub(super) baseline_distance: Option<f64>,
    pub(super) current_distance: Option<f64>,
    pub(super) best_feasible: bool,
    pub(super) best_distance: Option<f64>,
    pub(super) best_unit: Vec<f64>,
    pub(super) best_values: Vec<ParamValue>,
    pub(super) candidates: Vec<AudioToPatchCandidateView>,
    pub(super) selected_candidate_index: usize,
    pub(super) diff_overlay: Option<DiffOverlaySnapshot>,
    pub(super) stop_reason: Option<String>,
    pub(super) error_code: Option<String>,
    pub(super) error_message: Option<String>,
    pub(super) applied_revision: Option<ProjectRevision>,
    pub(super) rolled_back_to_revision: Option<ProjectRevision>,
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
}
