mod actions;
mod collab;
mod events;

use std::path::PathBuf;

use serde_json::Value;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge, UiEngineCommand,
};
use crate::config::LaunchConfig;
use crate::control::{ControlInspectSummary, execute_workspace_control_action};
use crate::views::WorkspaceViewState;

pub struct DawApp {
    pub(crate) bridge: Box<dyn UiEngineBridge>,
    pub(crate) config: LaunchConfig,
    pub(crate) workspace: WorkspaceViewState,
    pub(crate) viewport: Vec2,
    pub(crate) diff_ghost_hidden: bool,
}

impl DawApp {
    pub fn new(config: LaunchConfig) -> Result<Self, BridgeError> {
        let bridge = ShellEngineBridge::new()?;
        Ok(Self::with_bridge(Box::new(bridge), config))
    }

    pub fn with_bridge(bridge: Box<dyn UiEngineBridge>, config: LaunchConfig) -> Self {
        let mut workspace = WorkspaceViewState::default();
        let project = bridge.active_project();
        if let Some((track_id, track)) = project.tracks.iter().next() {
            workspace.timeline.selected_track_id = Some(*track_id);
            workspace.timeline.selected_clip_id = track.clips.keys().next().copied();
        }
        workspace.telemetry = bridge.workspace_telemetry();
        let collab = bridge.collab_status();
        workspace.pending_collab_changes = collab.pending_changes;
        workspace.collab_ab_preview_active = collab.preview_active;
        workspace.diff_overlay = bridge.diff_overlay_snapshot();
        workspace.audio_to_patch = bridge.audio_to_patch_snapshot();
        workspace.recovery_candidate = bridge.detect_startup_recovery();
        Self {
            bridge,
            config,
            workspace,
            viewport: Vec2::new(1280.0, 800.0),
            diff_ghost_hidden: false,
        }
    }

    pub fn initial_theme(&self) -> ThemeKind {
        self.config.theme
    }

    pub fn workspace(&self) -> &WorkspaceViewState {
        &self.workspace
    }

    pub fn workspace_mut(&mut self) -> &mut WorkspaceViewState {
        &mut self.workspace
    }

    pub fn inspect_summary(&self, state: &DawAppState) -> ControlInspectSummary {
        let project = self.bridge.active_project();
        let telemetry = self.bridge.workspace_telemetry();
        let collab = self.bridge.collab_status();
        let detailed = self.bridge.last_detailed_export_report();
        ControlInspectSummary::from_workspace(
            &state.snapshot,
            &project,
            state.theme,
            &self.workspace,
            &telemetry,
            &collab,
            detailed.as_ref(),
            self.bridge.midi_input_drained_count(),
        )
    }

    pub(crate) fn sync_workspace_from_bridge(&mut self) {
        self.workspace.telemetry = self.bridge.workspace_telemetry();
        let collab = self.bridge.collab_status();
        self.workspace.pending_collab_changes = collab.pending_changes;
        self.workspace.collab_ab_preview_active = collab.preview_active;
        self.workspace.audio_to_patch = self.bridge.audio_to_patch_snapshot();
        let has_overlay_source = collab.preview_active
            || self
                .workspace
                .audio_to_patch
                .as_ref()
                .is_some_and(|s| s.diff_overlay.is_some());
        if !has_overlay_source {
            self.diff_ghost_hidden = false;
        }
        self.workspace.diff_overlay = if self.diff_ghost_hidden {
            None
        } else {
            self.bridge.diff_overlay_snapshot()
        };

        let project = self.bridge.active_project();
        let track_valid = self
            .workspace
            .timeline
            .selected_track_id
            .is_some_and(|tid| project.tracks.contains_key(&tid));
        if !track_valid {
            self.workspace.timeline.selected_track_id = project.tracks.keys().next().copied();
            self.workspace.timeline.selected_clip_id = self
                .workspace
                .timeline
                .selected_track_id
                .and_then(|tid| project.tracks.get(&tid))
                .and_then(|t| t.clips.keys().next().copied());
        }
        let lane_valid = self
            .workspace
            .timeline
            .automation
            .selected_lane_id
            .is_some_and(|lid| project.automation_lanes.contains_key(&lid));
        if !lane_valid {
            self.workspace.timeline.automation.selected_lane_id =
                project.automation_lanes.keys().next().copied();
        }
    }

    pub fn dispatch_bridge(
        &mut self,
        state: &mut DawAppState,
        command: UiEngineCommand,
    ) -> Result<(), BridgeError> {
        let snapshot = self.bridge.dispatch(command)?;
        state.snapshot = snapshot;
        self.sync_workspace_from_bridge();
        Ok(())
    }

    pub fn execute_control(
        &mut self,
        state: &mut DawAppState,
        name: &str,
        params: &Value,
    ) -> Result<ControlInspectSummary, BridgeError> {
        let outcome = execute_workspace_control_action(
            self.bridge.as_mut(),
            &mut self.workspace,
            state.theme,
            &state.export_dir,
            name,
            params,
        )?;
        state.snapshot = outcome.snapshot;
        state.theme = outcome.theme;
        if name == "daw.collab.diff_ghost" {
            self.diff_ghost_hidden = self.workspace.diff_overlay.is_none();
        } else if matches!(name, "daw.collab.preview_begin" | "daw.collab.preview_slot") {
            self.diff_ghost_hidden = false;
        }
        self.sync_workspace_from_bridge();
        Ok(self.inspect_summary(state))
    }
}

pub struct DawAppState {
    pub snapshot: EngineSnapshot,
    pub theme: ThemeKind,
    pub export_dir: PathBuf,
    pub notice_message: Option<String>,
}

impl DawAppState {
    pub fn inspect_summary(&self) -> ControlInspectSummary {
        ControlInspectSummary::from_snapshot(&self.snapshot, self.theme)
    }
}
