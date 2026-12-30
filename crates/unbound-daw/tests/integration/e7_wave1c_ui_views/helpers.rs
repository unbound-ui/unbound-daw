use std::path::PathBuf;
use std::sync::Arc;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    BridgeError, CollabStatusSummary, EngineSnapshot, EngineStatus, ExportState, MeterLevels,
    SynthParamsSnapshot, TransportState, UiEngineBridge, UiEngineCommand,
};
use unbound_daw::views::meters::WorkspaceTelemetry;
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::acoustic::{ExportAcousticSummary, GateVerdictStatus};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::{AcousticReport, DetailedAcousticReport, DspNodeDescriptor};
use unbound_ui::theme::ThemeKind;

pub(super) struct E7ShellHarnessApp {
    pub(super) project: Project,
    pub(super) workspace: WorkspaceViewState,
    pub(super) theme: ThemeKind,
    pub(super) viewport_width: f32,
    pub(super) viewport_height: f32,
    pub(super) export_state: ExportState,
}

pub(super) struct E7ShellHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for E7ShellHarnessApp {
    type State = E7ShellHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let snapshot = make_test_snapshot(self.export_state.clone());
        E7ShellHarnessState {
            app_state: DawAppState {
                snapshot,
                theme: self.theme,
                export_dir: PathBuf::from("."),
                notice_message: None,
            },
            project: self.project.clone(),
            workspace: self.workspace.clone(),
        }
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let ctx = WorkspaceShellContext {
            app_state: &state.app_state,
            project: &state.project,
            workspace: &state.workspace,
            viewport_width: self.viewport_width,
            viewport_height: self.viewport_height,
            effective_scale: 1.0,
        };
        build_workspace_shell(&ctx, view);
    }
}

fn make_test_snapshot(export_state: ExportState) -> EngineSnapshot {
    EngineSnapshot {
        project_name: "测试工程".to_string(),
        project_revision: 1,
        transport: TransportState::Stopped,
        bpm_milli: 120_000,
        loop_enabled: false,
        playhead_tick: PPQ,
        bar: 1,
        beat: 1,
        tick_in_beat: 0,
        sample_rate_hz: 48_000,
        meters: MeterLevels::default(),
        can_undo: true,
        can_redo: false,
        undo_depth: 1,
        redo_depth: 0,
        status: EngineStatus::Ready,
        active_track_index: 0,
        tracks: Vec::new(),
        synth_params: SynthParamsSnapshot::default(),
        export_state,
        last_actor: None,
    }
}

pub(super) struct RecordingTempoBridge {
    project: Arc<Project>,
    pub(super) tempo_ops: Vec<TempoWriteOp>,
    pub(super) ts_ops: Vec<TimeSignatureWriteOp>,
    pub(super) stretch_calls: Vec<(TrackId, ClipId, AudioStretchMode, Option<StretchRatioMilli>)>,
    export_summary: Option<ExportAcousticSummary>,
}

impl RecordingTempoBridge {
    pub(super) fn new(
        project: Arc<Project>,
        export_summary: Option<ExportAcousticSummary>,
    ) -> Self {
        Self {
            project,
            tempo_ops: Vec::new(),
            ts_ops: Vec::new(),
            stretch_calls: Vec::new(),
            export_summary,
        }
    }

    fn dummy_snapshot() -> EngineSnapshot {
        make_test_snapshot(ExportState::Idle)
    }
}

impl UiEngineBridge for RecordingTempoBridge {
    fn snapshot(&self) -> EngineSnapshot {
        Self::dummy_snapshot()
    }

    fn dispatch(&mut self, _command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        Ok(Self::dummy_snapshot())
    }

    fn poll(&mut self, _dt_secs: f32) -> EngineSnapshot {
        Self::dummy_snapshot()
    }

    fn active_project(&self) -> Arc<Project> {
        Arc::clone(&self.project)
    }

    fn workspace_telemetry(&self) -> WorkspaceTelemetry {
        WorkspaceTelemetry::default()
    }

    fn dispatch_transaction(&mut self, _tx: Transaction) -> Result<EngineSnapshot, BridgeError> {
        Ok(Self::dummy_snapshot())
    }

    fn collab_status(&self) -> CollabStatusSummary {
        CollabStatusSummary::default()
    }

    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot> {
        None
    }

    fn collab_begin_preview(
        &mut self,
        _label: &str,
        _commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_switch_preview_slot(
        &mut self,
        _slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_rollback_to_revision(
        &mut self,
        _target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn last_export_report(&self) -> Option<AcousticReport> {
        None
    }

    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport> {
        None
    }

    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)> {
        Vec::new()
    }

    fn apply_tempo_write_op(
        &mut self,
        op: TempoWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.tempo_ops.push(op);
        Ok(Self::dummy_snapshot())
    }

    fn apply_time_signature_write_op(
        &mut self,
        op: TimeSignatureWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.ts_ops.push(op);
        Ok(Self::dummy_snapshot())
    }

    fn set_audio_clip_stretch_mode(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        mode: AudioStretchMode,
        ratio_milli: Option<StretchRatioMilli>,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.stretch_calls
            .push((track_id, clip_id, mode, ratio_milli));
        Ok(Self::dummy_snapshot())
    }

    fn last_export_summary(&self) -> Option<ExportAcousticSummary> {
        self.export_summary
    }
}

pub(super) fn sample_export_summary(clipped: bool) -> ExportAcousticSummary {
    ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -14.2,
        lufs_gated: true,
        true_peak_dbtp: if clipped { 0.3 } else { -1.4 },
        sample_peak_dbfs: if clipped { 0.0 } else { -1.5 },
        rms_dbfs: -16.8,
        clip_sample_count: if clipped { 4 } else { 0 },
        nan_inf_count: 0,
        gate_status: if clipped {
            GateVerdictStatus::Fail
        } else {
            GateVerdictStatus::Pass
        },
    }
}
