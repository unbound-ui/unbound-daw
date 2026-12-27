use serde::{Deserialize, Serialize};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_dsp::DetailedAcousticReport;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    CollabStatusSummary, EngineSnapshot, EngineStatus, ExportState, MeterLevels,
    SynthParamsSnapshot, TransportState,
};
use crate::control::{drawer_tab_slug, sanitize_dbfs, theme_label};
use crate::views::WorkspaceViewState;
use crate::views::layout::{BottomDrawerTab, DEFAULT_BOTTOM_DRAWER_HEIGHT_PX};
use crate::views::meters::{WorkspaceTelemetry, linear_to_dbfs};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlInspectSummary {
    pub project_name: String,
    pub project_revision: u64,
    pub theme: String,
    pub engine_status: EngineStatus,
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub loop_start_tick: Option<u64>,
    pub loop_end_tick: Option<u64>,
    pub bpm: f32,
    pub position: String,
    pub playhead_tick: u64,
    pub meters: MeterLevels,
    pub master_peak_dbfs_l: f32,
    pub master_peak_dbfs_r: f32,
    pub active_track_index: usize,
    pub track_count: usize,
    pub active_drawer_tab: String,
    pub bottom_drawer_open: bool,
    pub bottom_drawer_height_px: f32,
    pub right_inspector_open: bool,
    pub dsp_load_percent: f32,
    pub xrun_count: u64,
    pub swap_deferred_count: u64,
    pub track_meter_count: usize,
    pub bus_meter_count: usize,
    pub synth_params: SynthParamsSnapshot,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub export_state: ExportState,
    pub export_integrated_lufs: Option<f64>,
    pub export_peak_dbfs: Option<f64>,
    pub export_true_peak_dbtp: Option<f64>,
    pub export_toast_detail: Option<String>,
    pub collab_preview_active: bool,
    pub collab_active_slot: Option<String>,
    pub collab_pending_changes: usize,
    pub collab_diff_summary: String,
    pub diff_ghost_active: bool,
    pub diff_ghost_param_count: usize,
    pub diff_ghost_clip_count: usize,
    pub diff_ghost_note_count: usize,
    pub last_actor: Option<String>,
}

impl ControlInspectSummary {
    pub fn from_snapshot(snapshot: &EngineSnapshot, theme: ThemeKind) -> Self {
        Self {
            project_name: snapshot.project_name.clone(),
            project_revision: snapshot.project_revision,
            theme: theme_label(theme).to_string(),
            engine_status: snapshot.status,
            transport: snapshot.transport,
            loop_enabled: snapshot.loop_enabled,
            loop_start_tick: None,
            loop_end_tick: None,
            bpm: snapshot.bpm(),
            position: snapshot.formatted_position(),
            playhead_tick: snapshot.playhead_tick,
            meters: snapshot.meters,
            master_peak_dbfs_l: sanitize_dbfs(linear_to_dbfs(snapshot.meters.left_peak)),
            master_peak_dbfs_r: sanitize_dbfs(linear_to_dbfs(snapshot.meters.right_peak)),
            active_track_index: snapshot.active_track_index,
            track_count: snapshot.tracks.len(),
            active_drawer_tab: drawer_tab_slug(BottomDrawerTab::PianoRoll).to_string(),
            bottom_drawer_open: true,
            bottom_drawer_height_px: DEFAULT_BOTTOM_DRAWER_HEIGHT_PX,
            right_inspector_open: true,
            dsp_load_percent: 0.0,
            xrun_count: 0,
            swap_deferred_count: 0,
            track_meter_count: 0,
            bus_meter_count: 0,
            synth_params: snapshot.synth_params,
            can_undo: snapshot.can_undo,
            can_redo: snapshot.can_redo,
            undo_depth: snapshot.undo_depth,
            redo_depth: snapshot.redo_depth,
            export_state: snapshot.export_state.clone(),
            export_integrated_lufs: None,
            export_peak_dbfs: None,
            export_true_peak_dbtp: None,
            export_toast_detail: None,
            collab_preview_active: false,
            collab_active_slot: None,
            collab_pending_changes: 0,
            collab_diff_summary: "智能协同就绪：暂无待审变更".to_string(),
            diff_ghost_active: false,
            diff_ghost_param_count: 0,
            diff_ghost_clip_count: 0,
            diff_ghost_note_count: 0,
            last_actor: snapshot.last_actor.clone(),
        }
    }

    pub fn from_workspace(
        snapshot: &EngineSnapshot,
        project: &Project,
        theme: ThemeKind,
        workspace: &WorkspaceViewState,
        telemetry: &WorkspaceTelemetry,
        collab: &CollabStatusSummary,
        detailed_export: Option<&DetailedAcousticReport>,
    ) -> Self {
        let mut summary = Self::from_snapshot(snapshot, theme);
        summary.loop_start_tick = project.loop_region.map(|r| r.start().get());
        summary.loop_end_tick = project.loop_region.map(|r| r.end().get());
        summary.active_drawer_tab = drawer_tab_slug(workspace.layout.bottom_drawer_tab).to_string();
        summary.bottom_drawer_open = workspace.layout.bottom_drawer_open;
        summary.bottom_drawer_height_px = workspace.layout.bottom_drawer_height_px;
        summary.right_inspector_open = workspace.layout.right_inspector_open;
        summary.dsp_load_percent = telemetry.dsp_load_percent;
        summary.xrun_count = telemetry.xrun_count;
        summary.swap_deferred_count = telemetry.swap_deferred_count;
        summary.track_meter_count = telemetry.track_meters.len();
        summary.bus_meter_count = telemetry.bus_meters.len();
        summary.export_integrated_lufs = detailed_export.map(|r| r.integrated_lufs);
        summary.export_peak_dbfs = detailed_export.map(|r| r.core.peak_dbfs);
        summary.export_true_peak_dbtp = detailed_export.map(|r| r.true_peak_dbtp);
        summary.export_toast_detail = workspace
            .layout
            .toast_notice
            .as_ref()
            .and_then(|t| t.detail.clone());
        summary.collab_preview_active = collab.preview_active;
        summary.collab_active_slot = collab.active_slot.map(|slot| match slot {
            PreviewSlot::BaselineA => "baseline_a".to_string(),
            PreviewSlot::CandidateB => "candidate_b".to_string(),
        });
        summary.collab_pending_changes = collab.pending_changes;
        summary.collab_diff_summary = collab.diff_summary_text.clone();
        if let Some(overlay) = &workspace.diff_overlay {
            summary.diff_ghost_active = true;
            summary.diff_ghost_param_count = overlay.param_overlays.len();
            summary.diff_ghost_clip_count = overlay.clip_overlays.len();
            summary.diff_ghost_note_count = overlay.note_overlays.len();
        }
        summary
    }
}
