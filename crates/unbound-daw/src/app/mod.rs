mod actions;
mod automix_actions;
mod collab;
mod events;
mod m6_actions;
mod project_audio;
mod shortcuts;
mod tempo_actions;
pub mod theme_host;

use std::path::PathBuf;

use serde_json::Value;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

pub use crate::app::actions::m5::ProjectViewAdapter;
use crate::app::theme_host::DawThemeHost;
use crate::bridge::{
    BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge, UiEngineCommand,
    default_file_dialog_port,
};
use crate::config::LaunchConfig;
use crate::control::{ControlInspectSummary, execute_workspace_control_action};
use crate::views::WorkspaceViewState;
use crate::views::file_dialog::FileDialogPort;
use crate::views::studio_theme::StudioThemeManager;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::workspace_shell::SplitterId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePointerCapture {
    #[default]
    None,
    WorkspaceSplitter(SplitterId),
    TimelineMinimap,
    AudioWidgetKnob(u64),
    AudioWidgetFader(u64),
    DspEqBand(usize),
    MixerFxSlot,
}

pub struct DawApp {
    pub(crate) bridge: Box<dyn UiEngineBridge>,
    pub(crate) file_dialog: Box<dyn FileDialogPort>,
    pub(crate) config: LaunchConfig,
    pub(crate) workspace: WorkspaceViewState,
    pub(crate) theme_host: DawThemeHost,
    pub(crate) pointer_capture: ActivePointerCapture,
    pub(crate) viewport: Vec2,
    pub(crate) diff_ghost_hidden: bool,
    pub(crate) startup_notice: Option<String>,
    pub(crate) audition_note: Option<(usize, u8)>,
}

impl DawApp {
    pub fn new(config: LaunchConfig) -> Result<Self, BridgeError> {
        let bridge = ShellEngineBridge::new_with_mode(config.audio_output)?;
        let startup_notice = bridge.startup_audio_notice().map(ToOwned::to_owned);
        let mut app = Self::with_bridge(Box::new(bridge), config);
        app.startup_notice = startup_notice;
        Ok(app)
    }

    pub fn with_bridge(bridge: Box<dyn UiEngineBridge>, config: LaunchConfig) -> Self {
        let mut workspace = WorkspaceViewState::default();
        let initial_studio_id = match config.theme {
            ThemeKind::Light | ThemeKind::HighContrast => StudioThemeId::DaylightHighContrast,
            ThemeKind::Dark => StudioThemeId::MidnightStudio,
        };
        workspace.studio_theme = StudioThemeManager::new(initial_studio_id);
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
        let mem_snap = bridge.memory_budget_snapshot();
        workspace.crash_recovery.memory_hud.apply_telemetry_snapshot(
            mem_snap.total_bytes,
            mem_snap
                .undo_stack_bytes
                .saturating_add(mem_snap.redo_stack_bytes),
            mem_snap
                .peak_cache_bytes
                .saturating_add(mem_snap.pcm_cache_bytes),
            mem_snap.undo_depth,
            mem_snap.peak_cache_entries,
            mem_snap.peak_cache_pinned_entries,
        );
        workspace.waveform_peaks = bridge.waveform_peaks();
        workspace.midi_recording = Some(bridge.midi_recording_snapshot());
        workspace.automix = bridge.automix_snapshot();
        workspace.project_bundle.project_name = project.name.as_str().to_string();
        workspace.project_bundle.bundled_asset_count = project.audio_assets.len();
        workspace.audio_input_devices = bridge.audio_input_devices();
        workspace.selected_audio_input_id = bridge.selected_audio_input_id();
        workspace.audio_record_state = bridge.audio_record_state();
        workspace.last_export_summary = bridge.last_export_summary();
        if let Some(hw_snap) = bridge.hardware_prefs_snapshot() {
            workspace.hardware_prefs =
                crate::views::hardware_prefs::HardwarePrefsViewState::from_snapshot(
                    config.theme,
                    hw_snap,
                );
        }
        if let Ok(meta) = bridge.project_archive_metadata() {
            workspace.project_archive.sync_from_metadata(&meta);
        }
        let browser_items =
            ProjectViewAdapter::build_browser_items_from_presets(&workspace.preset_browser);
        if !browser_items.is_empty() {
            workspace.shell.browser_items = browser_items;
        }
        let presets_for_palette = workspace.preset_browser.catalog.list_all();
        workspace
            .command_palette
            .refresh_workspace_data(Some(&project), &presets_for_palette);
        let init_w = config.window_width as f32;
        let init_h = config.window_height as f32;
        let theme_host = DawThemeHost::with_default_path(config.theme);
        Self {
            bridge,
            file_dialog: default_file_dialog_port(),
            config,
            workspace,
            theme_host,
            pointer_capture: ActivePointerCapture::None,
            viewport: Vec2::new(init_w, init_h),
            diff_ghost_hidden: false,
            startup_notice: None,
            audition_note: None,
        }
    }

    pub fn with_file_dialog(mut self, dialog: Box<dyn FileDialogPort>) -> Self {
        self.file_dialog = dialog;
        self
    }

    pub fn initial_theme(&self) -> ThemeKind {
        self.config.theme
    }

    pub fn theme_host(&self) -> &DawThemeHost {
        &self.theme_host
    }

    pub fn theme_host_mut(&mut self) -> &mut DawThemeHost {
        &mut self.theme_host
    }

    pub fn pointer_capture(&self) -> ActivePointerCapture {
        self.pointer_capture
    }

    pub fn bridge_snapshot(&self) -> EngineSnapshot {
        self.bridge.snapshot()
    }

    pub fn active_project(&self) -> std::sync::Arc<unbound_daw_core::Project> {
        self.bridge.active_project()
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
        self.workspace.waveform_peaks = self.bridge.waveform_peaks();
        self.workspace.midi_recording = Some(self.bridge.midi_recording_snapshot());
        self.workspace.automix = self.bridge.automix_snapshot();
        self.workspace.audio_input_devices = self.bridge.audio_input_devices();
        self.workspace.selected_audio_input_id = self.bridge.selected_audio_input_id();
        self.workspace.audio_record_state = self.bridge.audio_record_state();
        self.workspace.last_export_summary = self.bridge.last_export_summary();
        if let Some(hw_snap) = self.bridge.hardware_prefs_snapshot() {
            self.workspace.hardware_prefs.sync_snapshot(hw_snap);
        }
        if let Ok(meta) = self.bridge.project_archive_metadata() {
            self.workspace.project_archive.sync_from_metadata(&meta);
        }
        let has_overlay_source = collab.preview_active
            || self
                .workspace
                .audio_to_patch
                .as_ref()
                .is_some_and(|s| s.diff_overlay.is_some())
            || self
                .workspace
                .automix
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
        let snapshot = self.bridge.snapshot();
        if let Some(tid) = self.workspace.timeline.selected_track_id
            && let Some(track_data) = ProjectViewAdapter::build_track_inspector_data(&project, tid)
        {
            self.workspace.shell.track_snapshot = track_data;
        }
        self.workspace.track_header_pro.tracks = ProjectViewAdapter::build_track_header_items(
            &project,
            &snapshot,
            &self.workspace.telemetry,
        );
        self.workspace.track_header_pro.selected_track_id =
            self.workspace.timeline.selected_track_id;
        let presets_for_palette = self.workspace.preset_browser.catalog.list_all();
        self.workspace
            .command_palette
            .refresh_workspace_data(Some(&project), &presets_for_palette);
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
        if outcome.theme != state.theme {
            let target_id = match outcome.theme {
                ThemeKind::Light | ThemeKind::HighContrast => StudioThemeId::DaylightHighContrast,
                ThemeKind::Dark => StudioThemeId::MidnightStudio,
            };
            let _ = self.theme_host.apply_studio_theme_id(target_id);
            state.theme = outcome.theme;
        }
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
