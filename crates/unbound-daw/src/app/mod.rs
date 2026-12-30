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
use crate::views::render_frame_guard::{DegradationTier, FrameBudgetGuard};
use crate::views::render_hidpi_snap::HiDpiScaleContext;
use crate::views::render_perf_inspector::{
    RenderModeLabel, RenderPerfInspectorAction, RenderPerfSummary,
};
use crate::views::studio_theme::StudioThemeManager;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::workspace_shell::{BottomDrawerGroup, SplitterId};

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
    pub(crate) effective_scale: f32,
    pub(crate) last_frame_primitives: u32,
    pub(crate) render_project_revision: u64,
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
            effective_scale: 1.0,
            last_frame_primitives: 0,
            render_project_revision: 0,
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

    pub fn effective_scale(&self) -> f32 {
        self.effective_scale
    }

    pub(crate) fn sync_effective_scale(&mut self, raw_scale: f32) -> bool {
        let next = HiDpiScaleContext::from_raw_sanitized(raw_scale).scale_factor();
        if (next - self.effective_scale).abs() > 1e-3 {
            self.effective_scale = next;
            self.workspace.render_cache.invalidate_all();
            self.workspace.invalidation.mark_static_dirty();
            self.workspace.render_inspector.snapshot.display_scale = next;
            self.workspace.render_inspector.summary = RenderPerfSummary::from_snapshot(
                &self.workspace.render_inspector.snapshot,
                self.workspace.render_inspector.quality_preference,
            );
            return true;
        }
        false
    }

    pub(crate) fn apply_render_perf_inspector_action(
        &mut self,
        state: &DawAppState,
        action: RenderPerfInspectorAction,
    ) -> unbound_app::prelude::DirtyFlags {
        let changed = self.workspace.render_inspector.apply_action(action);
        match action {
            RenderPerfInspectorAction::SelectQuality(pref) => {
                self.workspace.frame_guard = if pref.target_fps() >= 100.0 {
                    FrameBudgetGuard::for_120fps()
                } else {
                    FrameBudgetGuard::for_60fps()
                };
            }
            RenderPerfInspectorAction::ResetMetrics => {
                self.workspace.frame_guard.reset();
                self.workspace.render_cache.invalidate_all();
            }
            RenderPerfInspectorAction::ToggleExpanded
            | RenderPerfInspectorAction::SetExpanded(true)
                if self.workspace.render_inspector.expanded =>
            {
                self.workspace.layout.bottom_drawer_open = true;
                self.workspace.layout.perf_export_drawer_active = true;
                self.workspace.shell.active_bottom_group = BottomDrawerGroup::Performance;
            }
            _ => {}
        }
        let resolved_theme = DawThemeId::from_theme_kind(state.theme);
        if self.workspace.render_inspector.theme_id.theme_kind() != state.theme {
            self.workspace.render_inspector.theme_id = resolved_theme;
        }
        if changed {
            unbound_app::prelude::DirtyFlags::PAINT | unbound_app::prelude::DirtyFlags::LAYOUT
        } else {
            unbound_app::prelude::DirtyFlags::NONE
        }
    }

    pub(crate) fn record_render_frame_metrics(&mut self, frame_time_ms: f32, primitive_count: u32) {
        let sanitized_ms = if frame_time_ms.is_finite() && frame_time_ms >= 0.0 {
            frame_time_ms
        } else {
            0.0
        };
        self.last_frame_primitives = primitive_count;
        let decision = self
            .workspace
            .frame_guard
            .record_frame(sanitized_ms, primitive_count);
        let stats = self.workspace.frame_guard.timing_stats();
        let snap = &mut self.workspace.render_inspector.snapshot;
        snap.frame_time_ms = sanitized_ms;
        snap.fps = if stats.measured_fps > 0.0 {
            stats.measured_fps.clamp(1.0, 240.0)
        } else {
            60.0
        };
        snap.p50_frame_ms = stats.p50_ms;
        snap.p95_frame_ms = stats.p95_ms;
        snap.p99_frame_ms = stats.p99_ms;
        snap.display_scale = self.effective_scale;
        snap.primitive_count = primitive_count as usize;
        snap.primitive_limit = decision.effective_primitive_budget as usize;
        let cache_hit = (self.workspace.render_cache.hit_rate() * 100.0) as f32;
        if cache_hit.is_finite() && cache_hit > 0.0 {
            snap.cache_reuse_percent = cache_hit.clamp(0.0, 100.0);
        }
        snap.render_mode = match decision.current_tier {
            DegradationTier::Full => RenderModeLabel::FullDetail,
            DegradationTier::TrimDecor => RenderModeLabel::BalancedDetail,
            DegradationTier::CoarseLod => RenderModeLabel::SmoothPriority,
            DegradationTier::InteractiveSafe => RenderModeLabel::InteractiveSafe,
        };
        if snap.history_frame_ms.len() >= 32 {
            snap.history_frame_ms.remove(0);
        }
        snap.history_frame_ms.push(sanitized_ms);
        self.workspace.render_inspector.summary = RenderPerfSummary::from_snapshot(
            &self.workspace.render_inspector.snapshot,
            self.workspace.render_inspector.quality_preference,
        );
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
        if snapshot.project_revision != self.render_project_revision {
            self.render_project_revision = snapshot.project_revision;
            self.workspace.render_cache.invalidate_all();
            self.workspace.invalidation.mark_static_dirty();
        }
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
