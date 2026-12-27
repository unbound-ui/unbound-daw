use std::path::PathBuf;

use serde_json::Value;
use unbound_app::prelude::{
    AppContext, AppEvent, AppKey, Application, DirtyFlags, EventOutcome, LayoutQuery, ViewBuilder,
};
use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, Timebase};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, EngineSnapshot, ExportState, ShellEngineBridge, TransportState, UiEngineBridge,
    UiEngineCommand,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, LaunchConfig};
use crate::control::{ControlInspectSummary, execute_workspace_control_action};
use crate::views::layout::ToastNotice;
use crate::views::viewmodel::{WorkspaceAction, compile_workspace_action};
use crate::views::whitebox::default_synth_param;
use crate::views::{
    DawAction, KEY_SHELL_ROOT, WorkspaceShellContext, WorkspaceViewState, build_workspace_shell,
};

pub struct DawApp {
    bridge: Box<dyn UiEngineBridge>,
    config: LaunchConfig,
    workspace: WorkspaceViewState,
    viewport: Vec2,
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
        Self {
            bridge,
            config,
            workspace,
            viewport: Vec2::new(1280.0, 800.0),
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
        let telemetry = self.bridge.workspace_telemetry();
        let collab = self.bridge.collab_status();
        let detailed = self.bridge.last_detailed_export_report();
        ControlInspectSummary::from_workspace(
            &state.snapshot,
            state.theme,
            &self.workspace,
            &telemetry,
            &collab,
            detailed.map(|r| r.integrated_lufs),
            detailed.map(|r| r.true_peak_dbtp),
        )
    }

    fn sync_workspace_from_bridge(&mut self) {
        self.workspace.telemetry = self.bridge.workspace_telemetry();
        let collab = self.bridge.collab_status();
        self.workspace.pending_collab_changes = collab.pending_changes;
        self.workspace.collab_ab_preview_active = collab.preview_active;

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
        self.sync_workspace_from_bridge();
        Ok(self.inspect_summary(state))
    }

    pub fn apply_action(&mut self, state: &mut DawAppState, action: DawAction) -> DirtyFlags {
        state.notice_message = None;
        let is_export = matches!(action, DawAction::ExportWav);
        let result = match action {
            DawAction::TogglePlay => self.bridge.dispatch(UiEngineCommand::TogglePlay),
            DawAction::Stop => self.bridge.dispatch(UiEngineCommand::Stop),
            DawAction::ToggleLoop => self.bridge.dispatch(UiEngineCommand::ToggleLoop),
            DawAction::AdjustBpmMilli(delta) => {
                let current = i64::from(state.snapshot.bpm_milli);
                let target = (current + i64::from(delta)).clamp(20_000, 400_000) as u32;
                self.bridge.dispatch(UiEngineCommand::SetBpmMilli {
                    bpm_milli: target,
                    actor: Actor::Human,
                })
            }
            DawAction::Undo => self.bridge.dispatch(UiEngineCommand::Undo),
            DawAction::Redo => self.bridge.dispatch(UiEngineCommand::Redo),
            DawAction::ExportWav => self.bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: state.export_dir.clone(),
                file_name: DEFAULT_EXPORT_FILE_NAME.to_string(),
            }),
            DawAction::SetThemeIndex(index) => {
                state.theme = if index == 1 {
                    ThemeKind::Light
                } else {
                    ThemeKind::Dark
                };
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            DawAction::SelectTrack(idx) => {
                let res = self.bridge.dispatch(UiEngineCommand::SelectTrack(idx));
                if let Ok(ref snap) = res
                    && let Some(track) = snap.tracks.get(snap.active_track_index)
                {
                    let tid = unbound_daw_core::id::TrackId::new(track.id);
                    self.workspace.timeline.selected_track_id = Some(tid);
                    self.workspace.timeline.selected_clip_id = self
                        .bridge
                        .active_project()
                        .tracks
                        .get(&tid)
                        .and_then(|t| t.clips.keys().next().copied());
                }
                res
            }
            DawAction::ToggleTrackMute(idx) => {
                self.bridge.dispatch(UiEngineCommand::ToggleTrackMute {
                    track_index: idx,
                    actor: Actor::Human,
                })
            }
            DawAction::ToggleTrackSolo(idx) => {
                self.bridge.dispatch(UiEngineCommand::ToggleTrackSolo {
                    track_index: idx,
                    actor: Actor::Human,
                })
            }
            DawAction::SetSynthParam { key, value } => {
                self.bridge.dispatch(UiEngineCommand::SetSynthParam {
                    key,
                    value: f64::from(value),
                    actor: Actor::Human,
                })
            }
        };

        match result {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                if is_export
                    && let ExportState::Completed { path, bytes } = &state.snapshot.export_state
                {
                    let file_name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(DEFAULT_EXPORT_FILE_NAME);
                    let detail = if let Some(report) = self.bridge.last_detailed_export_report() {
                        format!(
                            "{} KB · {:.1} LUFS · {:.1} dB",
                            bytes / 1024,
                            report.integrated_lufs,
                            report.true_peak_dbtp
                        )
                    } else {
                        format!("{} KB", bytes / 1024)
                    };
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: format!("导出完成：{file_name}"),
                        detail: Some(detail),
                        is_error: false,
                    });
                }
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: err.to_string(),
                    detail: None,
                    is_error: true,
                });
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn apply_workspace_action(
        &mut self,
        state: &mut DawAppState,
        action: WorkspaceAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match action {
            WorkspaceAction::SetBottomDrawerTab(tab) => {
                self.workspace.layout.select_bottom_tab(tab);
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::ToggleBottomDrawer => {
                self.workspace.layout.toggle_bottom_drawer();
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::SetBottomDrawerHeight(height) => {
                self.workspace.layout.resize_bottom_drawer(height);
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::ToggleRightInspector => {
                self.workspace.layout.toggle_right_inspector();
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::SetTimelineQuantize(grid) => {
                self.workspace.timeline.quantize_grid = grid;
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::SetPianoRollQuantize(grid) => {
                self.workspace.piano_roll.quantize_grid = grid;
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::SelectTrack { track_id } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                let project = self.bridge.active_project();
                if let Some(track) = project.tracks.get(&track_id) {
                    self.workspace.timeline.selected_clip_id = track.clips.keys().next().copied();
                }
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(state, UiEngineCommand::SelectTrack(idx));
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::SelectClip { track_id, clip_id } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                self.workspace.timeline.selected_clip_id = Some(clip_id);
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::SeekTick(tick) => {
                let _ = self.dispatch_bridge(state, UiEngineCommand::SeekTick(tick));
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::LiveNoteOn {
                track_id,
                pitch,
                velocity,
            } => {
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(
                        state,
                        UiEngineCommand::LiveNoteOn {
                            track_index: idx,
                            pitch,
                            velocity,
                        },
                    );
                }
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::LiveNoteOff { track_id, pitch } => {
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(
                        state,
                        UiEngineCommand::LiveNoteOff {
                            track_index: idx,
                            pitch,
                        },
                    );
                }
                return DirtyFlags::PAINT;
            }
            WorkspaceAction::SetSynthParamFine { key, value } => {
                return self.apply_action(state, DawAction::SetSynthParam { key, value });
            }
            WorkspaceAction::ResetSynthParam { key } => {
                let value = default_synth_param(key);
                return self.apply_action(state, DawAction::SetSynthParam { key, value });
            }
            WorkspaceAction::OpenCollabDiff => {
                let status = self.bridge.collab_status();
                if status.preview_active {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: "变更对比".to_string(),
                        detail: Some(status.diff_summary_text),
                        is_error: false,
                    });
                } else {
                    let project = self.bridge.active_project();
                    let next_bpm_milli = (project.timebase.bpm_milli().get() + 4_000)
                        .clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
                    if let Ok(bpm) = BpmMilli::new(next_bpm_milli) {
                        let next_tb = Timebase::new(bpm, project.timebase.time_signature());
                        match self.bridge.collab_begin_preview(
                            "智能协同编曲建议",
                            vec![Command::SetTimebase { timebase: next_tb }],
                        ) {
                            Ok(next_status) => {
                                state.snapshot = self.bridge.snapshot();
                                self.sync_workspace_from_bridge();
                                self.workspace.layout.toast_notice = Some(ToastNotice {
                                    message: "变更对比已开启".to_string(),
                                    detail: Some(next_status.diff_summary_text),
                                    is_error: false,
                                });
                            }
                            Err(err) => {
                                self.workspace.layout.toast_notice = Some(ToastNotice {
                                    message: err.to_string(),
                                    detail: None,
                                    is_error: true,
                                });
                            }
                        }
                    }
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::ToggleCollabAbPreview => {
                let current = self.bridge.collab_status();
                let res = if !current.preview_active {
                    let project = self.bridge.active_project();
                    let next_bpm_milli = (project.timebase.bpm_milli().get() + 4_000)
                        .clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
                    match BpmMilli::new(next_bpm_milli) {
                        Ok(bpm) => {
                            let next_tb = Timebase::new(bpm, project.timebase.time_signature());
                            self.bridge.collab_begin_preview(
                                "智能协同 A/B 试听",
                                vec![Command::SetTimebase { timebase: next_tb }],
                            )
                        }
                        Err(err) => Err(BridgeError::InvalidParam(err.to_string())),
                    }
                } else {
                    let next_slot = match current.active_slot {
                        Some(PreviewSlot::CandidateB) => PreviewSlot::BaselineA,
                        _ => PreviewSlot::CandidateB,
                    };
                    self.bridge.collab_switch_preview_slot(next_slot)
                };
                match res {
                    Ok(next_status) => {
                        state.snapshot = self.bridge.snapshot();
                        self.sync_workspace_from_bridge();
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: "A/B 试听已切换".to_string(),
                            detail: Some(next_status.diff_summary_text),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: err.to_string(),
                            detail: None,
                            is_error: true,
                        });
                    }
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            WorkspaceAction::RollbackLastCollab => {
                let current = self.bridge.collab_status();
                let res = if current.preview_active {
                    self.bridge.collab_discard_preview()
                } else {
                    let target_rev = current.base_revision.unwrap_or(0);
                    self.bridge.collab_rollback_to_revision(target_rev)
                };
                match res {
                    Ok(next_status) => {
                        state.snapshot = self.bridge.snapshot();
                        self.sync_workspace_from_bridge();
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: "已完成一键回滚".to_string(),
                            detail: Some(next_status.diff_summary_text),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: err.to_string(),
                            detail: None,
                            is_error: true,
                        });
                    }
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            ref tx_action => {
                let project = self.bridge.active_project();
                match compile_workspace_action(&project, tx_action, Actor::Human) {
                    Ok(Some(tx)) => match self.bridge.dispatch_transaction(tx) {
                        Ok(snapshot) => {
                            state.snapshot = snapshot;
                            self.sync_workspace_from_bridge();
                        }
                        Err(err) => {
                            state.notice_message = Some(err.to_string());
                        }
                    },
                    Ok(None) => {}
                    Err(err) => {
                        state.notice_message = Some(err.to_string());
                    }
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
        }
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

impl Application for DawApp {
    type State = DawAppState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.sync_workspace_from_bridge();
        DawAppState {
            snapshot: self.bridge.snapshot(),
            theme: self.config.theme,
            export_dir: self.config.export_dir.clone(),
            notice_message: None,
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if matches!(event, AppEvent::Click { .. }) {
            if let Some(action) = event.action::<DawAction>(ctx) {
                let dirty = self.apply_action(state, action);
                return EventOutcome::new(dirty);
            }
            if let Some(action) = event.action::<WorkspaceAction>(ctx) {
                let dirty = self.apply_workspace_action(state, action);
                return EventOutcome::new(dirty);
            }
        }

        match event {
            AppEvent::Tick { dt } => {
                let was_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active();
                state.snapshot = self.bridge.poll(dt);
                self.workspace.telemetry = self.bridge.workspace_telemetry();
                self.workspace.meter_hold.update(
                    state.snapshot.meters.left_peak,
                    state.snapshot.meters.right_peak,
                    dt,
                );
                let is_active = state.snapshot.transport == TransportState::Playing
                    || state.snapshot.meters.left_peak > 0.0
                    || state.snapshot.meters.right_peak > 0.0
                    || self.workspace.meter_hold.is_active();
                if was_active || is_active {
                    EventOutcome::new(DirtyFlags::PAINT)
                } else {
                    EventOutcome::new(DirtyFlags::NONE)
                }
            }
            AppEvent::Theme { kind } => {
                state.theme = kind;
                EventOutcome::new(DirtyFlags::PAINT)
            }
            AppEvent::Key {
                key,
                pressed: true,
                modifiers,
            } => {
                let primary_mod = modifiers.ctrl || modifiers.meta;
                match key {
                    AppKey::Space if !primary_mod => {
                        let dirty = self.apply_action(state, DawAction::TogglePlay);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('z' | 'Z') if primary_mod && modifiers.shift => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('z' | 'Z') if primary_mod => {
                        let dirty = self.apply_action(state, DawAction::Undo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Character('y' | 'Y') if primary_mod => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Undo => {
                        let dirty = self.apply_action(state, DawAction::Undo);
                        EventOutcome::new(dirty)
                    }
                    AppKey::Redo => {
                        let dirty = self.apply_action(state, DawAction::Redo);
                        EventOutcome::new(dirty)
                    }
                    _ => EventOutcome::new(DirtyFlags::NONE),
                }
            }
            _ => EventOutcome::new(DirtyFlags::NONE),
        }
    }

    fn on_after_layout(
        &mut self,
        _state: &mut Self::State,
        layout: &LayoutQuery<'_>,
        _ctx: &mut AppContext,
    ) -> DirtyFlags {
        if let Some(rect) = layout.widget_rect(KEY_SHELL_ROOT)
            && rect.size.x >= 320.0
            && rect.size.y >= 240.0
            && ((rect.size.x - self.viewport.x).abs() > 1.0
                || (rect.size.y - self.viewport.y).abs() > 1.0)
        {
            self.viewport = rect.size;
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }
        DirtyFlags::NONE
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let project = self.bridge.active_project();
        let ctx = WorkspaceShellContext {
            app_state: state,
            project: &project,
            workspace: &self.workspace,
            viewport_width: self.viewport.x,
            viewport_height: self.viewport.y,
        };
        build_workspace_shell(&ctx, view);
    }
}
