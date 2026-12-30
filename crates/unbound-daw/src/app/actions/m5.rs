use unbound_app::prelude::{AppContext, DirtyFlags};
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::preset_library::PresetKind;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::theme::ThemeKind;

use crate::app::{DawApp, DawAppState};
use crate::bridge::{EngineSnapshot, TransportState, UiEngineCommand};
use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::command_palette::{CommandPaletteAction, CommandPaletteTarget};
use crate::views::dsp_curves::DspCurvesAction;
use crate::views::file_dialog::FileDialogKind;
use crate::views::layout::ToastNotice;
use crate::views::meters::{StereoMeterHoldState, WorkspaceTelemetry};
use crate::views::mixer::{FxSlotAction, MixerPanoramaAction, SendMatrixAction};
use crate::views::piano_roll_compose::PianoRollComposeAction;
use crate::views::piano_roll_lanes::PianoRollLanesAction;
use crate::views::studio_theme::StudioThemeAction;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_transport::StudioTransportAction;
use crate::views::timeline_clip_ops::ClipBatchCommit;
use crate::views::timeline_nav::TimelineNavAction;
use crate::views::track_header_pro::{
    InstrumentCategory, MiniMeterInput, TrackHeaderProAction, TrackHeaderProItem, TrackStatusFlags,
};
use crate::views::viewmodel::WorkspaceAction;
use crate::views::visualizers::VisualizerSuiteAction;
use crate::views::welcome_hub::{
    WelcomeHubAction, WelcomeHubEvent, build_demo_song_project, build_template_project,
};
use crate::views::workspace_shell::{
    BottomDrawerGroup, BrowserCategory, BrowserItem, ClipInspectorData, InspectorContext,
    TrackInspectorData, WorkspaceShellAction,
};
use crate::views::{ActiveWorkspacePane, DawAction, PresetBrowserUiState};

const TRACK_COLORS_RGBA: [[u8; 4]; 8] = [
    [66, 153, 225, 255],
    [72, 187, 120, 255],
    [237, 137, 54, 255],
    [159, 122, 234, 255],
    [237, 100, 166, 255],
    [56, 178, 172, 255],
    [236, 201, 75, 255],
    [245, 101, 101, 255],
];

pub struct ProjectViewAdapter;

impl ProjectViewAdapter {
    pub fn track_id_to_index(project: &Project, track_id: TrackId) -> Option<usize> {
        project.tracks.keys().position(|&id| id == track_id)
    }

    pub fn track_index_to_id(project: &Project, track_index: usize) -> Option<TrackId> {
        project.tracks.keys().nth(track_index).copied()
    }

    pub fn build_track_inspector_data(
        project: &Project,
        track_id: TrackId,
    ) -> Option<TrackInspectorData> {
        let track = project.tracks.get(&track_id)?;
        let idx = Self::track_id_to_index(project, track_id).unwrap_or(0);
        Some(TrackInspectorData {
            track_id: track_id.get(),
            name: track.name.as_str().to_string(),
            color_rgba: TRACK_COLORS_RGBA[idx % TRACK_COLORS_RGBA.len()],
            gain_db: track.gain_db.get() as f32,
            pan: track.pan.get() as f32,
            input_route: "全部 MIDI 输入".to_string(),
            output_route: "主总线".to_string(),
            muted: track.mute,
            soloed: track.solo,
            frozen: false,
        })
    }

    pub fn build_clip_inspector_data(
        project: &Project,
        track_id: TrackId,
        clip_id: unbound_daw_core::id::ClipId,
    ) -> Option<ClipInspectorData> {
        let track = project.tracks.get(&track_id)?;
        let clip = track.clips.get(&clip_id)?;
        let ticks_per_beat = PPQ.max(1);
        let ticks_per_bar =
            ticks_per_beat * u64::from(project.timebase.time_signature().numerator().max(1));
        let start = clip.start.get();
        let start_bar = (start / ticks_per_bar) as u32 + 1;
        let start_beat = ((start % ticks_per_bar) / ticks_per_beat) as u32 + 1;
        let length_bars = (clip.duration.get() as f32 / ticks_per_bar as f32).max(0.25);
        Some(ClipInspectorData {
            clip_id: clip_id.get(),
            name: clip.name.as_str().to_string(),
            start_bar,
            start_beat,
            length_bars,
            transpose_semitones: 0,
            gain_db: 0.0,
            elastic_stretch_enabled: false,
        })
    }

    pub fn build_track_header_items(
        project: &Project,
        snapshot: &EngineSnapshot,
        telemetry: &WorkspaceTelemetry,
    ) -> Vec<TrackHeaderProItem> {
        project
            .tracks
            .iter()
            .enumerate()
            .map(|(idx, (&track_id, track))| {
                let meter_reading = telemetry.track_meter(track_id.get());
                let meter = MiniMeterInput {
                    left_peak_linear: meter_reading.peak_l.max(snapshot.meters.left_peak * 0.25),
                    right_peak_linear: meter_reading.peak_r.max(snapshot.meters.right_peak * 0.25),
                    muted: track.mute,
                    clipped: meter_reading.clipped,
                    hold: Some(StereoMeterHoldState::default()),
                };
                let instrument = if track.name.as_str().contains("鼓") {
                    InstrumentCategory::Drums
                } else if track.name.as_str().contains("贝斯") {
                    InstrumentCategory::Bass
                } else if track.name.as_str().contains("钢琴") {
                    InstrumentCategory::Piano
                } else {
                    InstrumentCategory::Synth
                };
                TrackHeaderProItem {
                    track_id,
                    name: track.name.as_str().to_string(),
                    color_index: (idx % 12) as u8,
                    instrument,
                    flags: TrackStatusFlags {
                        mute: track.mute,
                        solo: track.solo,
                        record_arm: false,
                        frozen: false,
                        input_monitor: false,
                    },
                    gain_db: track.gain_db.get(),
                    pan: track.pan.get(),
                    meter,
                    audio_record_active: false,
                    frozen_duration_secs: None,
                }
            })
            .collect()
    }

    pub fn build_browser_items_from_presets(presets: &PresetBrowserUiState) -> Vec<BrowserItem> {
        presets
            .catalog
            .list_all()
            .iter()
            .map(|p| {
                let (category, tag) = match p.kind {
                    PresetKind::SynthPatch => (BrowserCategory::Presets, "合成音色"),
                    PresetKind::DrumSamplerKit => (BrowserCategory::AudioAssets, "鼓组采样"),
                    PresetKind::MasteringChain => (BrowserCategory::EffectChains, "母带链路"),
                };
                BrowserItem {
                    id: p.id.as_str().to_string(),
                    title: p.name.as_str().to_string(),
                    subtitle: p.category.as_str().to_string(),
                    category,
                    tag: tag.to_string(),
                }
            })
            .collect()
    }
}

impl DawApp {
    pub fn sync_m5_projections(&mut self, state: &DawAppState) {
        let project = self.bridge.active_project();
        self.workspace.shell.theme = state.theme;
        self.workspace.command_palette.theme = state.theme;
        self.workspace.welcome_hub.theme = state.theme;
        self.workspace.timeline_nav.theme = state.theme;
        self.workspace.track_header_pro.theme = state.theme;
        self.workspace.piano_roll_lanes.theme = state.theme;
        self.workspace.visualizer_suite.theme = state.theme;
        self.workspace.dsp_curves.theme = state.theme;
        self.workspace.audio_widgets.theme = state.theme;
        self.workspace.content_browser.theme = state.theme;

        let browser_items =
            ProjectViewAdapter::build_browser_items_from_presets(&self.workspace.preset_browser);
        if !browser_items.is_empty() {
            self.workspace.shell.browser_items = browser_items;
        }

        let selected_tid = self
            .workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied());
        if let Some(tid) = selected_tid {
            if let Some(track_data) = ProjectViewAdapter::build_track_inspector_data(&project, tid)
            {
                self.workspace.shell.track_snapshot = track_data;
            }
            if let Some(cid) = self.workspace.timeline.selected_clip_id
                && let Some(clip_data) =
                    ProjectViewAdapter::build_clip_inspector_data(&project, tid, cid)
            {
                self.workspace.shell.clip_snapshot = clip_data;
            }
        }

        let existing_items = self.workspace.track_header_pro.tracks.clone();
        let mut next_items = ProjectViewAdapter::build_track_header_items(
            &project,
            &state.snapshot,
            &self.workspace.telemetry,
        );
        for item in &mut next_items {
            if let Some(prev) = existing_items.iter().find(|p| p.track_id == item.track_id) {
                item.color_index = prev.color_index;
                item.instrument = prev.instrument;
                item.flags.record_arm = prev.flags.record_arm;
                item.flags.frozen = prev.flags.frozen;
                item.flags.input_monitor = prev.flags.input_monitor;
            }
        }
        self.workspace.track_header_pro.tracks = next_items;
        self.workspace.track_header_pro.selected_track_id = selected_tid;
        self.workspace
            .content_browser
            .quick_load_context
            .selected_track_id = selected_tid;

        let presets_for_palette = self.workspace.preset_browser.catalog.list_all();
        self.workspace
            .command_palette
            .refresh_workspace_data(Some(&project), &presets_for_palette);
    }

    pub fn apply_studio_theme_action(
        &mut self,
        state: &mut DawAppState,
        action: StudioThemeAction,
        ctx: Option<&mut AppContext>,
    ) -> DirtyFlags {
        let current_id = self.workspace.studio_theme.active_id();
        let target_id = match action {
            StudioThemeAction::SelectTheme(id) => id,
            StudioThemeAction::SelectThemeByIndex(idx) => {
                StudioThemeId::from_index(idx).unwrap_or(current_id)
            }
            StudioThemeAction::CycleNextTheme => current_id.next(),
            StudioThemeAction::CyclePreviousTheme => current_id.previous(),
            StudioThemeAction::ResetToDefaultTheme => StudioThemeId::default(),
            StudioThemeAction::TogglePreviewPanel => {
                let _ = self.workspace.studio_theme.apply_action(action);
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
        };

        let _ = self
            .workspace
            .studio_theme
            .apply_action(StudioThemeAction::SelectTheme(target_id));

        let mut dirty = match self.theme_host.apply_studio_theme_id(target_id) {
            Ok((_outcome, flags)) => flags,
            Err(_) => DirtyFlags::THEME_LUT | DirtyFlags::PAINT,
        };
        if let Some(app_ctx) = ctx {
            dirty |= self.theme_host.sync_to_context(app_ctx);
        }
        state.theme = target_id.theme_kind();
        self.workspace.shell.theme = state.theme;
        self.workspace.command_palette.theme = state.theme;
        self.workspace.welcome_hub.theme = state.theme;
        self.workspace.timeline_nav.theme = state.theme;
        self.workspace.track_header_pro.theme = state.theme;
        self.workspace.piano_roll_lanes.theme = state.theme;
        self.workspace.visualizer_suite.theme = state.theme;
        self.workspace.dsp_curves.theme = state.theme;
        self.workspace.audio_widgets.theme = state.theme;
        self.workspace.content_browser.theme = state.theme;
        dirty
    }

    pub fn apply_workspace_shell_action(
        &mut self,
        state: &mut DawAppState,
        action: WorkspaceShellAction,
    ) -> DirtyFlags {
        match &action {
            WorkspaceShellAction::ActivateBrowserItem(preset_id) => {
                let pid = preset_id.clone();
                let _ = self.workspace.shell.apply_action(action);
                return self.apply_workspace_action(state, WorkspaceAction::LoadM3Preset(pid));
            }
            WorkspaceShellAction::ToggleTrackMute => {
                if let Some(tid) = self.workspace.timeline.selected_track_id {
                    let project = self.bridge.active_project();
                    if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, tid) {
                        let _ = self.workspace.shell.apply_action(action);
                        return self.apply_action(state, DawAction::ToggleTrackMute(idx));
                    }
                }
            }
            WorkspaceShellAction::ToggleTrackSolo => {
                if let Some(tid) = self.workspace.timeline.selected_track_id {
                    let project = self.bridge.active_project();
                    if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, tid) {
                        let _ = self.workspace.shell.apply_action(action);
                        return self.apply_action(state, DawAction::ToggleTrackSolo(idx));
                    }
                }
            }
            WorkspaceShellAction::SelectBottomGroup(group) => {
                self.workspace.layout.clear_special_drawers();
                self.workspace.active_pane = match group {
                    BottomDrawerGroup::Arrangement => ActiveWorkspacePane::PianoRoll,
                    BottomDrawerGroup::Mixing => ActiveWorkspacePane::Mixer,
                    BottomDrawerGroup::SoundDesign => ActiveWorkspacePane::DspCurves,
                    BottomDrawerGroup::Mastering | BottomDrawerGroup::Performance => {
                        ActiveWorkspacePane::Timeline
                    }
                };
            }
            WorkspaceShellAction::SwitchInspectorToTrack => {
                self.workspace.shell.inspector_context =
                    InspectorContext::Track(self.workspace.shell.track_snapshot.clone());
            }
            WorkspaceShellAction::SwitchInspectorToClip => {
                self.workspace.shell.inspector_context =
                    InspectorContext::Clip(self.workspace.shell.clip_snapshot.clone());
            }
            _ => {}
        }

        if self.workspace.shell.apply_action(action).unwrap_or(false) {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn apply_command_palette_action(
        &mut self,
        state: &mut DawAppState,
        action: CommandPaletteAction,
    ) -> DirtyFlags {
        let outcome = self.workspace.command_palette.apply_action(action);
        let _ = self
            .workspace
            .command_palette
            .sync_focus_tracker(&mut self.workspace.text_input_focus);

        let mut dirty = if outcome.changed {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        };
        if let Some(target) = outcome.executed {
            dirty |= self.route_command_palette_target(state, target);
        }
        dirty
    }

    pub fn route_command_palette_target(
        &mut self,
        state: &mut DawAppState,
        target: CommandPaletteTarget,
    ) -> DirtyFlags {
        match target {
            CommandPaletteTarget::Shortcut(cmd) => self.execute_shortcut_command(state, cmd),
            CommandPaletteTarget::ToggleTheme => {
                let next_id = if state.theme == ThemeKind::Dark {
                    StudioThemeId::DaylightHighContrast
                } else {
                    StudioThemeId::MidnightStudio
                };
                self.apply_studio_theme_action(state, StudioThemeAction::SelectTheme(next_id), None)
            }
            CommandPaletteTarget::ToggleBottomDrawer => {
                self.apply_workspace_shell_action(state, WorkspaceShellAction::ToggleBottomDrawer)
            }
            CommandPaletteTarget::ToggleRightInspector => {
                self.apply_workspace_shell_action(state, WorkspaceShellAction::ToggleRightInspector)
            }
            CommandPaletteTarget::ToggleTempoTrack => {
                self.workspace.tempo_track.expanded = !self.workspace.tempo_track.expanded;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CommandPaletteTarget::OpenPresetBrowser => {
                self.workspace.shell.left_browser_open = true;
                self.workspace.layout.preset_browser_active = true;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CommandPaletteTarget::OpenMasteringRack => {
                self.workspace.shell.bottom_drawer_open = true;
                self.workspace.shell.active_bottom_group = BottomDrawerGroup::Mastering;
                self.workspace.layout.mastering_drawer_active = true;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CommandPaletteTarget::OpenSamplerMatrix => {
                self.workspace.shell.bottom_drawer_open = true;
                self.workspace.shell.active_bottom_group = BottomDrawerGroup::SoundDesign;
                self.workspace.layout.sampler_drawer_active = true;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CommandPaletteTarget::OpenPerfExportHud => {
                self.workspace.shell.bottom_drawer_open = true;
                self.workspace.shell.active_bottom_group = BottomDrawerGroup::Performance;
                self.workspace.layout.perf_export_drawer_active = true;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CommandPaletteTarget::OpenHardwarePrefs => self.open_hardware_prefs_modal(),
            CommandPaletteTarget::OpenProjectArchive => self.open_project_archive_modal(
                crate::views::project_archive::ArchiveDialogTab::ArchiveConfirm,
            ),
            CommandPaletteTarget::OpenAssetRelocator => self.open_project_archive_modal(
                crate::views::project_archive::ArchiveDialogTab::MissingAssetRelocator,
            ),
            CommandPaletteTarget::OpenStreamingDelivery => self.open_streaming_delivery_modal(),
            CommandPaletteTarget::OpenCollabProposalReview => {
                self.open_collab_proposal_review_modal()
            }
            CommandPaletteTarget::OpenShortcutCheatsheet => {
                self.apply_command_palette_action(state, CommandPaletteAction::OpenCheatsheet)
            }
            CommandPaletteTarget::SelectTrack { track_id } => {
                let project = self.bridge.active_project();
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    self.apply_action(state, DawAction::SelectTrack(idx))
                } else {
                    DirtyFlags::NONE
                }
            }
            CommandPaletteTarget::ToggleTrackMute { track_id } => {
                let project = self.bridge.active_project();
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    self.apply_action(state, DawAction::ToggleTrackMute(idx))
                } else {
                    DirtyFlags::NONE
                }
            }
            CommandPaletteTarget::ToggleTrackSolo { track_id } => {
                let project = self.bridge.active_project();
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    self.apply_action(state, DawAction::ToggleTrackSolo(idx))
                } else {
                    DirtyFlags::NONE
                }
            }
            CommandPaletteTarget::LoadPreset { preset_id } => {
                self.apply_workspace_action(state, WorkspaceAction::LoadM3Preset(preset_id))
            }
        }
    }

    pub fn apply_studio_transport_action(
        &mut self,
        state: &mut DawAppState,
        action: StudioTransportAction,
    ) -> DirtyFlags {
        let forwarded = self.workspace.studio_transport.apply_action(action);
        let Some(cmd) = forwarded else {
            let metro = &self.workspace.studio_transport.metronome;
            let _ = self.dispatch_bridge(
                state,
                UiEngineCommand::SetMetronomeConfig {
                    enabled: metro.enabled,
                    volume_percent: metro.volume_percent,
                    count_in_bars: metro.count_in.bars(),
                },
            );
            return DirtyFlags::PAINT;
        };

        match cmd {
            StudioTransportAction::TogglePlay => self.apply_action(state, DawAction::TogglePlay),
            StudioTransportAction::Stop => self.apply_action(state, DawAction::Stop),
            StudioTransportAction::ReturnToZero => {
                let _ = self.dispatch_bridge(state, UiEngineCommand::SeekTick(0));
                DirtyFlags::PAINT
            }
            StudioTransportAction::ToggleLoop => self.apply_action(state, DawAction::ToggleLoop),
            StudioTransportAction::ToggleRecord => {
                self.apply_workspace_action(state, WorkspaceAction::ToggleMidiRecord)
            }
            StudioTransportAction::AdjustBpmMilli(delta) => {
                self.apply_action(state, DawAction::AdjustBpmMilli(delta))
            }
            StudioTransportAction::SetBpmMilli(bpm_milli) => {
                let _ = self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetBpmMilli {
                        bpm_milli,
                        actor: Actor::Human,
                    },
                );
                DirtyFlags::PAINT
            }
            StudioTransportAction::OpenCommandPalette => {
                self.apply_command_palette_action(state, CommandPaletteAction::OpenPalette)
            }
            StudioTransportAction::OpenPerformanceDetails => {
                self.workspace.shell.bottom_drawer_open = true;
                self.workspace.shell.active_bottom_group = BottomDrawerGroup::Performance;
                self.workspace.layout.perf_export_drawer_active = true;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            _ => DirtyFlags::PAINT,
        }
    }

    pub fn apply_welcome_hub_action(
        &mut self,
        state: &mut DawAppState,
        action: WelcomeHubAction,
    ) -> DirtyFlags {
        if self.workspace.welcome_hub.apply_action(action).is_err() {
            return DirtyFlags::PAINT;
        }
        let events = self.workspace.welcome_hub.drain_events();
        let mut dirty = DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        for event in events {
            match event {
                WelcomeHubEvent::CreateBlankProject => {
                    if let Ok(name) = NonEmptyString::new("未命名空白工程") {
                        let timebase = self.bridge.active_project().timebase;
                        let project = Project::new(name, timebase);
                        if let Ok(snap) = self.bridge.load_generated_project(project) {
                            state.snapshot = snap;
                            self.workspace.welcome_hub_visible = false;
                            self.workspace.active_pane = ActiveWorkspacePane::Timeline;
                            self.sync_workspace_from_bridge();
                        }
                    }
                }
                WelcomeHubEvent::CreateFromTemplate(template_id) => {
                    if let Ok(project) = build_template_project(template_id)
                        && let Ok(snap) = self.bridge.load_generated_project(project)
                    {
                        state.snapshot = snap;
                        self.workspace.welcome_hub_visible = false;
                        self.workspace.active_pane = ActiveWorkspacePane::Timeline;
                        self.sync_workspace_from_bridge();
                    }
                }
                WelcomeHubEvent::OpenDemoSong { id, autoplay } => {
                    if let Ok(project) = build_demo_song_project(id)
                        && let Ok(snap) = self.bridge.load_generated_project(project)
                    {
                        state.snapshot = snap;
                        self.workspace.welcome_hub_visible = false;
                        self.workspace.active_pane = ActiveWorkspacePane::Timeline;
                        self.sync_workspace_from_bridge();
                        if autoplay {
                            dirty |= self.apply_action(state, DawAction::TogglePlay);
                        }
                    }
                }
                WelcomeHubEvent::OpenRecentProject(path) => {
                    dirty |= self.handle_open_project_bundle_path(state, &path);
                    self.workspace.welcome_hub_visible = false;
                }
                WelcomeHubEvent::OpenFileDialog => {
                    dirty |= self.run_file_dialog(state, FileDialogKind::OpenProject);
                }
                WelcomeHubEvent::Dismiss { .. } => {
                    self.workspace.welcome_hub_visible = false;
                    self.workspace.active_pane = ActiveWorkspacePane::Timeline;
                }
                WelcomeHubEvent::StartupPreferenceChanged { .. }
                | WelcomeHubEvent::RecentListChanged => {}
            }
        }
        dirty
    }

    pub fn apply_timeline_nav_action(
        &mut self,
        _state: &mut DawAppState,
        action: TimelineNavAction,
    ) -> DirtyFlags {
        let Ok(changed) = self.workspace.timeline_nav.apply_action(action) else {
            return DirtyFlags::NONE;
        };
        if changed {
            self.workspace.timeline.pixels_per_tick =
                self.workspace.timeline_nav.viewport.pixels_per_tick;
            self.workspace.timeline.scroll_x_ticks =
                self.workspace.timeline_nav.viewport.scroll_x_ticks;
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn apply_clip_batch_commit(
        &mut self,
        state: &mut DawAppState,
        commit: ClipBatchCommit,
    ) -> DirtyFlags {
        match commit {
            ClipBatchCommit::BatchDeleteClips { clips } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Midi { track_id, clip_id } =
                        clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::RemoveMidiClip { track_id, clip_id },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::SplitAtPlayhead {
                clips,
                playhead_tick,
            } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Midi { track_id, clip_id } =
                        clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::SplitMidiClip {
                                track_id,
                                clip_id,
                                split_tick: playhead_tick,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::BatchDuplicateClips { clips } => {
                let project = self.bridge.active_project();
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Midi { track_id, clip_id } =
                        clip_ref
                        && let Some(clip) = project
                            .tracks
                            .get(&track_id)
                            .and_then(|t| t.clips.get(&clip_id))
                    {
                        let new_start = clip.start.get().saturating_add(clip.duration.get());
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::DuplicateMidiClip {
                                track_id,
                                source_clip_id: clip_id,
                                target_start_tick: new_start,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::BatchMoveClips {
                clips, delta_ticks, ..
            } => {
                let project = self.bridge.active_project();
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Midi { track_id, clip_id } =
                        clip_ref
                        && let Some(clip) = project
                            .tracks
                            .get(&track_id)
                            .and_then(|t| t.clips.get(&clip_id))
                    {
                        let target_start = (clip.start.get() as i64 + delta_ticks).max(0) as u64;
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::MoveMidiClip {
                                track_id,
                                clip_id,
                                start_tick: target_start,
                                duration_ticks: clip.duration.get(),
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::ConvertAudioToMidiDrums { clips } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Audio {
                        track_id,
                        audio_clip_id,
                    } = clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::ConvertAudioClipToMidi {
                                track_id,
                                audio_clip_id,
                                mode: unbound_daw_dsp::audio_to_midi::AudioToMidiMode::Drums,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::ConvertAudioToMidiMelody { clips } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Audio {
                        track_id,
                        audio_clip_id,
                    } = clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::ConvertAudioClipToMidi {
                                track_id,
                                audio_clip_id,
                                mode: unbound_daw_dsp::audio_to_midi::AudioToMidiMode::Melody,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::ConvertAudioToMidiHarmony { clips } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Audio {
                        track_id,
                        audio_clip_id,
                    } = clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::ConvertAudioClipToMidi {
                                track_id,
                                audio_clip_id,
                                mode: unbound_daw_dsp::audio_to_midi::AudioToMidiMode::Harmony,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ClipBatchCommit::AnalyzeAudioClipHarmony { clips } => {
                for clip_ref in clips {
                    if let crate::views::timeline_clip_ops::ClipRef::Audio {
                        track_id,
                        audio_clip_id,
                    } = clip_ref
                    {
                        let _ = self.apply_workspace_action(
                            state,
                            WorkspaceAction::AnalyzeAudioClipHarmony {
                                track_id,
                                audio_clip_id,
                            },
                        );
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            _ => DirtyFlags::PAINT,
        }
    }

    pub fn apply_track_header_pro_action(
        &mut self,
        state: &mut DawAppState,
        action: TrackHeaderProAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        match &action {
            TrackHeaderProAction::SelectTrack { track_id } => {
                let _ = self.workspace.track_header_pro.apply_action(action.clone());
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, *track_id) {
                    return self.apply_action(state, DawAction::SelectTrack(idx));
                }
            }
            TrackHeaderProAction::ToggleMute { track_id } => {
                let _ = self.workspace.track_header_pro.apply_action(action.clone());
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, *track_id) {
                    return self.apply_action(state, DawAction::ToggleTrackMute(idx));
                }
            }
            TrackHeaderProAction::ToggleSolo { track_id } => {
                let _ = self.workspace.track_header_pro.apply_action(action.clone());
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, *track_id) {
                    return self.apply_action(state, DawAction::ToggleTrackSolo(idx));
                }
            }
            TrackHeaderProAction::SelectTrackColor {
                track_id,
                color_index,
            } => {
                let tid = *track_id;
                let cidx = *color_index;
                let _ = self.workspace.track_header_pro.apply_action(action);
                let _ = self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetTrackColorIndex {
                        track_id: tid,
                        color_index: cidx,
                        actor: Actor::Human,
                    },
                );
                return DirtyFlags::PAINT;
            }
            TrackHeaderProAction::ToggleRecordArm { track_id } => {
                let tid = *track_id;
                let _ = self.workspace.track_header_pro.apply_action(action);
                let armed = self
                    .workspace
                    .track_header_pro
                    .tracks
                    .iter()
                    .find(|t| t.track_id == tid)
                    .is_some_and(|t| t.flags.record_arm);
                let _ = self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetTrackRecordArm {
                        track_id: tid,
                        armed,
                        actor: Actor::Human,
                    },
                );
                return DirtyFlags::PAINT;
            }
            TrackHeaderProAction::ToggleInputMonitor { track_id } => {
                let tid = *track_id;
                let _ = self.workspace.track_header_pro.apply_action(action);
                let monitoring = self
                    .workspace
                    .track_header_pro
                    .tracks
                    .iter()
                    .find(|t| t.track_id == tid)
                    .is_some_and(|t| t.flags.input_monitor);
                let _ = self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetTrackMonitor {
                        track_id: tid,
                        monitoring,
                        actor: Actor::Human,
                    },
                );
                return DirtyFlags::PAINT;
            }
            _ => {}
        }

        if self
            .workspace
            .track_header_pro
            .apply_action(action)
            .unwrap_or(false)
        {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn apply_piano_roll_compose_action(
        &mut self,
        state: &mut DawAppState,
        action: PianoRollComposeAction,
    ) -> DirtyFlags {
        match action {
            PianoRollComposeAction::Undo => return self.apply_action(state, DawAction::Undo),
            PianoRollComposeAction::Redo => return self.apply_action(state, DawAction::Redo),
            PianoRollComposeAction::SwitchToGhostTrack(target) => {
                let project = self.bridge.active_project();
                self.workspace.timeline.selected_track_id = Some(target.track_id);
                self.workspace.timeline.selected_clip_id = Some(target.clip_id);
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, target.track_id)
                {
                    return self.apply_action(state, DawAction::SelectTrack(idx));
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            _ => {}
        }
        let project = self.bridge.active_project();
        let track_id = self
            .workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied());
        let clip_id = track_id.and_then(|tid| {
            self.workspace.timeline.selected_clip_id.or_else(|| {
                project
                    .tracks
                    .get(&tid)
                    .and_then(|t| t.clips.keys().next().copied())
            })
        });
        if let (Some(tid), Some(cid)) = (track_id, clip_id) {
            match self.bridge.execute_piano_roll_compose_action(
                &mut self.workspace.piano_roll_compose,
                tid,
                cid,
                &self.workspace.piano_roll.selected_notes,
                &action,
            ) {
                Ok(_outcome) => {
                    state.snapshot = self.bridge.snapshot();
                    self.sync_workspace_from_bridge();
                    return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
                }
                Err(err) => {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: err.to_string(),
                        detail: None,
                        is_error: true,
                    });
                    return DirtyFlags::PAINT;
                }
            }
        }
        DirtyFlags::NONE
    }

    pub fn apply_piano_roll_lanes_action(
        &mut self,
        state: &mut DawAppState,
        action: PianoRollLanesAction,
    ) -> DirtyFlags {
        match action {
            PianoRollLanesAction::Undo => return self.apply_action(state, DawAction::Undo),
            PianoRollLanesAction::Redo => return self.apply_action(state, DawAction::Redo),
            _ => {}
        }
        let project = self.bridge.active_project();
        let track_id = self
            .workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied());
        let clip_id = track_id.and_then(|tid| {
            self.workspace.timeline.selected_clip_id.or_else(|| {
                project
                    .tracks
                    .get(&tid)
                    .and_then(|t| t.clips.keys().next().copied())
            })
        });
        if let (Some(tid), Some(cid)) = (track_id, clip_id) {
            match self.bridge.execute_piano_roll_lanes_action(
                &mut self.workspace.piano_roll_lanes,
                tid,
                cid,
                &self.workspace.piano_roll.selected_notes,
                &action,
            ) {
                Ok(_changed) => {
                    state.snapshot = self.bridge.snapshot();
                    self.sync_workspace_from_bridge();
                    return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
                }
                Err(err) => {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: err.to_string(),
                        detail: None,
                        is_error: true,
                    });
                    return DirtyFlags::PAINT;
                }
            }
        }
        DirtyFlags::NONE
    }

    pub fn apply_mixer_panorama_action(
        &mut self,
        state: &mut DawAppState,
        action: MixerPanoramaAction,
    ) -> DirtyFlags {
        let view_changed = self.workspace.mixer_panorama.apply_view_action(&action);
        let project = self.bridge.active_project();
        let res = match action {
            MixerPanoramaAction::SetTrackGainDb { track_id, gain_db } => {
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    self.dispatch_bridge(
                        state,
                        UiEngineCommand::SetTrackGainDb {
                            track_index: idx,
                            gain_db,
                            actor: Actor::Human,
                        },
                    )
                } else {
                    Ok(())
                }
            }
            MixerPanoramaAction::SetTrackPan { track_id, pan } => {
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    self.dispatch_bridge(
                        state,
                        UiEngineCommand::SetTrackPan {
                            track_index: idx,
                            pan,
                            actor: Actor::Human,
                        },
                    )
                } else {
                    Ok(())
                }
            }
            MixerPanoramaAction::ToggleTrackMute { track_id } => {
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    return self.apply_action(state, DawAction::ToggleTrackMute(idx));
                }
                Ok(())
            }
            MixerPanoramaAction::ToggleTrackSolo { track_id } => {
                if let Some(idx) = ProjectViewAdapter::track_id_to_index(&project, track_id) {
                    return self.apply_action(state, DawAction::ToggleTrackSolo(idx));
                }
                Ok(())
            }
            MixerPanoramaAction::ToggleTrackRecordArm { track_id } => self.dispatch_bridge(
                state,
                UiEngineCommand::SetTrackRecordArm {
                    track_id,
                    armed: true,
                    actor: Actor::Human,
                },
            ),
            MixerPanoramaAction::SendMatrix(send_act) => match send_act {
                SendMatrixAction::AddSend {
                    track_id,
                    target_bus,
                    tap,
                } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::AddTrackSend {
                        track_id,
                        target_bus,
                        tap,
                        actor: Actor::Human,
                    },
                ),
                SendMatrixAction::RemoveSend { track_id, send_id } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::RemoveTrackSend {
                        track_id,
                        send_id,
                        actor: Actor::Human,
                    },
                ),
                SendMatrixAction::SetGainDb {
                    track_id,
                    send_id,
                    gain_db,
                } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetTrackSendGainDb {
                        track_id,
                        send_id,
                        gain_db,
                        actor: Actor::Human,
                    },
                ),
                SendMatrixAction::SetTap {
                    track_id,
                    send_id,
                    tap,
                } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetTrackSendTap {
                        track_id,
                        send_id,
                        tap,
                        actor: Actor::Human,
                    },
                ),
                SendMatrixAction::ToggleEnabled { track_id, send_id } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::ToggleTrackSendEnabled {
                        track_id,
                        send_id,
                        actor: Actor::Human,
                    },
                ),
            },
            MixerPanoramaAction::FxSlot(fx_act) => match fx_act {
                FxSlotAction::Reorder(ev) => self.dispatch_bridge(
                    state,
                    UiEngineCommand::ReorderTrackFxSlot {
                        track_id: ev.track_id,
                        node_id: ev.node_id,
                        from_index: ev.from_index,
                        to_index: ev.to_index,
                        actor: Actor::Human,
                    },
                ),
                FxSlotAction::SetWetDry {
                    track_id,
                    node_id,
                    wet_dry,
                } => self.dispatch_bridge(
                    state,
                    UiEngineCommand::SetFxWetDry {
                        track_id,
                        node_id,
                        wet_dry,
                        actor: Actor::Human,
                    },
                ),
                FxSlotAction::OpenEditor { .. } => {
                    self.workspace.shell.bottom_drawer_open = true;
                    self.workspace.shell.active_bottom_group = BottomDrawerGroup::SoundDesign;
                    self.workspace.layout.clear_special_drawers();
                    Ok(())
                }
                FxSlotAction::ToggleBypass { .. } => Ok(()),
            },
            _ => Ok(()),
        };
        if let Err(err) = res {
            self.workspace.layout.toast_notice = Some(ToastNotice {
                message: err.to_string(),
                detail: None,
                is_error: true,
            });
        }
        if view_changed {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::PAINT
        }
    }

    pub fn apply_visualizer_suite_action(
        &mut self,
        _state: &mut DawAppState,
        action: VisualizerSuiteAction,
    ) -> DirtyFlags {
        if self.workspace.visualizer_suite.apply_action(action) {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn apply_dsp_curves_action(
        &mut self,
        _state: &mut DawAppState,
        action: DspCurvesAction,
    ) -> DirtyFlags {
        if self.workspace.dsp_curves.apply_action(action) {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn apply_audio_widget_action(
        &mut self,
        _state: &mut DawAppState,
        action: AudioWidgetAction,
    ) -> DirtyFlags {
        if self
            .workspace
            .audio_widgets
            .apply_action(action)
            .unwrap_or(false)
        {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn pump_m5_animations(&mut self, state: &DawAppState, dt_secs: f32) -> DirtyFlags {
        let mut dirty = DirtyFlags::NONE;
        let clamped_dt = dt_secs.clamp(0.001, 0.1);
        let delta_ms = (clamped_dt * 1000.0).round() as u64;

        self.workspace.studio_transport.advance_clock(delta_ms);

        let is_playing = state.snapshot.transport == TransportState::Playing;
        if self
            .workspace
            .timeline_nav
            .apply_action(TimelineNavAction::AdvanceFrame {
                dt_sec: clamped_dt,
                playhead_tick: state.snapshot.playhead_tick,
                is_playing,
            })
            .unwrap_or(false)
        {
            self.workspace.timeline.pixels_per_tick =
                self.workspace.timeline_nav.viewport.pixels_per_tick;
            self.workspace.timeline.scroll_x_ticks =
                self.workspace.timeline_nav.viewport.scroll_x_ticks;
            dirty |= DirtyFlags::PAINT;
        }

        let frame = self.bridge.latest_acoustic_frame();
        if frame.sequence != self.workspace.visualizer_suite.last_frame_sequence {
            self.workspace
                .visualizer_suite
                .ingest_frame(&frame, clamped_dt);
            dirty |= DirtyFlags::PAINT;
        }

        let gr_entries = self.bridge.channel_gr_telemetry();
        let decay_db = 18.0 * clamped_dt;
        for (tid, gr) in gr_entries {
            self.workspace.mixer_panorama.update_channel_gr(
                tid,
                gr.gain_reduction_db,
                decay_db,
                gr.compressor_present,
                gr.compressor_bypassed,
            );
            if gr.gain_reduction_db.abs() > 0.05 {
                dirty |= DirtyFlags::PAINT;
            }
        }
        let master_gr = self.bridge.master_gr_telemetry();
        self.workspace.mixer_panorama.master_gr = master_gr;
        if master_gr.gain_reduction_db.abs() > 0.05 {
            dirty |= DirtyFlags::PAINT;
        }

        let now_ms = self.workspace.studio_transport.monotonic_clock_ms;
        let _ = self.theme_host.poll_persistence_at(now_ms);

        if self.workspace.content_browser.audition.is_playing() {
            let peak = state
                .snapshot
                .meters
                .left_peak
                .max(state.snapshot.meters.right_peak);
            if self
                .workspace
                .content_browser
                .apply_action(
                    crate::views::content_browser::ContentBrowserAction::TickAudition {
                        delta_ms: delta_ms as u32,
                        peak_level: peak,
                    },
                )
                .unwrap_or(false)
            {
                dirty |= DirtyFlags::PAINT;
            }
        }

        dirty
    }
}
