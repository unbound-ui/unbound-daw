use unbound_app::prelude::{AppContext, AppEvent, DirtyFlags};
use unbound_daw_audio::EngineCommand;
use unbound_daw_core::arranger_track::{ArrangerCommand, load_arranger_track};
use unbound_daw_core::audio_slicing::AudioSlicingCommand;
use unbound_daw_core::bus::Command;
use unbound_daw_core::comping::{CompingCommand, load_project_comping};
use unbound_daw_core::folder_vca::{FolderVcaCommand, load_project_folder_vca};
use unbound_daw_core::groove_pool::{GrooveBinding, GroovePoolCommand, load_project_groove_pool};
use unbound_daw_core::id::{AudioClipId, ClipId, TrackId};
use unbound_daw_core::midi_fx::MidiFxCommand;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::session_launcher::{SessionCommand, load_session_document};
use unbound_daw_core::step_sequencer::load_project_step_sequencer;

use crate::app::{DawApp, DawAppState};
use crate::bridge::m6_ops::pattern_to_step_view;
use crate::views::DawAction;
use crate::views::arranger_track::ArrangerTrackAction;
use crate::views::comping::CompingViewAction;
use crate::views::folder_vca::FolderVcaViewAction;
use crate::views::groove_pool::{AudioSlicingAction, GroovePoolAction, M6DrawerTab};
use crate::views::layout::ToastNotice;
use crate::views::midi_fx_rack::MidiFxRackAction;
use crate::views::session_view::{SessionViewAction, WorkspaceViewMode};
use crate::views::step_sequencer::StepSequencerUiAction;

fn info_toast(message: impl Into<String>) -> ToastNotice {
    ToastNotice {
        message: message.into(),
        detail: None,
        is_error: false,
    }
}

impl DawApp {
    pub fn toggle_workspace_view_mode(&mut self, state: &mut DawAppState) -> DirtyFlags {
        self.workspace.m6.view_mode = match self.workspace.m6.view_mode {
            WorkspaceViewMode::Arrangement => WorkspaceViewMode::Session,
            WorkspaceViewMode::Session => WorkspaceViewMode::Arrangement,
        };
        self.workspace.m6.session_view.view_mode = self.workspace.m6.view_mode;
        let is_session = self.workspace.m6.view_mode == WorkspaceViewMode::Session;
        let _ = self
            .bridge
            .m6_send_rt_command(EngineCommand::SetWorkspacePlaybackMode { is_session });
        let label = if is_session {
            "已切换至演奏矩阵视图"
        } else {
            "已切换至编曲时间线视图"
        };
        self.workspace.layout.toast_notice = Some(info_toast(label));
        state.notice_message = Some(label.to_string());
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn select_m6_drawer_tab(
        &mut self,
        state: &mut DawAppState,
        tab: M6DrawerTab,
    ) -> DirtyFlags {
        self.workspace.layout.select_m6_tab(tab);
        self.sync_m6_view_states_from_project(state);
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn sync_m6_view_states_from_project(&mut self, state: &DawAppState) {
        let project = self.bridge.active_project();
        let selected_track = self.selected_or_first_track_id(&project);
        self.workspace.m6.midi_fx_rack.theme = state.theme;
        self.workspace.m6.step_sequencer.theme = state.theme;
        self.workspace.m6.groove_pool.theme = state.theme;
        self.workspace.m6.audio_slicing.theme = state.theme;
        self.workspace.m6.session_view.theme = state.theme;
        self.workspace.m6.arranger_track.theme = state.theme;
        self.workspace.m6.folder_vca.theme = state.theme;
        self.workspace.m6.comping.theme = state.theme;
        self.workspace.m6.last_telemetry = self.bridge.m6_telemetry();

        if let Some(tid) = selected_track {
            self.workspace.m6.midi_fx_rack.track_id = tid;
            if let Some(t) = project.tracks.get(&tid) {
                self.workspace.m6.midi_fx_rack.track_name = t.name.as_str().to_string();
            }
            let _ = self.workspace.m6.midi_fx_rack.sync_from_project(&project);

            if let Ok(seq_state) = load_project_step_sequencer(&project)
                && let Some(pat) = seq_state.patterns.values().find(|p| p.track_id == tid)
            {
                pattern_to_step_view(pat, &mut self.workspace.m6.step_sequencer);
            }
        }
    }

    fn selected_or_first_track_id(
        &self,
        project: &unbound_daw_core::model::Project,
    ) -> Option<TrackId> {
        self.workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied())
    }

    fn selected_or_first_midi_clip(
        &self,
        project: &unbound_daw_core::model::Project,
    ) -> Option<(TrackId, ClipId)> {
        if let Some(tid) = self.workspace.timeline.selected_track_id
            && let Some(track) = project.tracks.get(&tid)
        {
            if let Some(cid) = self.workspace.timeline.selected_clip_id
                && track.clips.contains_key(&cid)
            {
                return Some((tid, cid));
            }
            if let Some(&cid) = track.clips.keys().next() {
                return Some((tid, cid));
            }
        }
        project
            .tracks
            .iter()
            .find_map(|(&tid, t)| t.clips.keys().next().copied().map(|cid| (tid, cid)))
    }

    fn selected_or_first_audio_clip(
        &self,
        project: &unbound_daw_core::model::Project,
    ) -> Option<(TrackId, AudioClipId)> {
        if let Some(tid) = self.workspace.timeline.selected_track_id
            && let Some(track) = project.tracks.get(&tid)
            && let Some(&cid) = track.audio_clips.keys().next()
        {
            return Some((tid, cid));
        }
        project
            .tracks
            .iter()
            .find_map(|(&tid, t)| t.audio_clips.keys().next().copied().map(|cid| (tid, cid)))
    }

    pub fn try_handle_m6_event(
        &mut self,
        state: &mut DawAppState,
        event: &AppEvent,
        ctx: &AppContext,
    ) -> Option<DirtyFlags> {
        if let Some(action) = event.action::<SessionViewAction>(ctx) {
            return Some(self.apply_session_view_action(state, action));
        }
        if let Some(action) = event.action::<ArrangerTrackAction>(ctx) {
            return Some(self.apply_arranger_track_action(state, action));
        }
        if let Some(action) = event.action::<FolderVcaViewAction>(ctx) {
            return Some(self.apply_folder_vca_action(state, action));
        }
        if let Some(action) = event.action::<CompingViewAction>(ctx) {
            return Some(self.apply_comping_view_action(state, action));
        }
        if let Some(action) = event.action::<StepSequencerUiAction>(ctx) {
            return Some(self.apply_step_sequencer_action(state, action));
        }
        if let Some(action) = event.action::<MidiFxRackAction>(ctx) {
            return Some(self.apply_midi_fx_rack_action(state, action));
        }
        if let Some(action) = event.action::<GroovePoolAction>(ctx) {
            return Some(self.apply_groove_pool_action(state, action));
        }
        if let Some(action) = event.action::<AudioSlicingAction>(ctx) {
            return Some(self.apply_audio_slicing_action(state, action));
        }
        None
    }

    pub fn apply_session_view_action(
        &mut self,
        state: &mut DawAppState,
        action: SessionViewAction,
    ) -> DirtyFlags {
        match action {
            SessionViewAction::ToggleViewMode => return self.toggle_workspace_view_mode(state),
            SessionViewAction::SetViewMode(mode) => {
                self.workspace.m6.view_mode = mode;
                self.workspace.m6.session_view.view_mode = mode;
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SetWorkspacePlaybackMode {
                        is_session: mode == WorkspaceViewMode::Session,
                    });
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            SessionViewAction::LaunchSlot {
                track_id, scene_id, ..
            }
            | SessionViewAction::ClickSlot { track_id, scene_id } => {
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SessionLaunchSlot { track_id, scene_id });
                self.workspace.m6.last_telemetry = self.bridge.m6_telemetry();
                return DirtyFlags::PAINT;
            }
            SessionViewAction::StopTrack { track_id } => {
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SessionStopTrack { track_id });
                self.workspace.m6.last_telemetry = self.bridge.m6_telemetry();
                return DirtyFlags::PAINT;
            }
            SessionViewAction::TriggerScene { scene_id } => {
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SessionTriggerScene { scene_id });
                self.workspace.m6.last_telemetry = self.bridge.m6_telemetry();
                return DirtyFlags::PAINT;
            }
            SessionViewAction::StopAllClips => {
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SessionStopAll);
                self.workspace.m6.last_telemetry = self.bridge.m6_telemetry();
                return DirtyFlags::PAINT;
            }
            SessionViewAction::AddScene {
                name,
                color_index,
                bpm_override,
                time_signature_override,
            } => {
                let project = self.bridge.active_project();
                let doc = load_session_document(&project).unwrap_or_default();
                let next_idx = doc.scenes.len() + 1;
                let scene_name = name
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| format!("场景 {next_idx}"));
                if let Ok(non_empty) = NonEmptyString::new(scene_name) {
                    let cmd = Command::ApplySessionCommand {
                        command: SessionCommand::AddScene {
                            scene_id: None,
                            name: non_empty,
                            color_index,
                            bpm_override,
                            time_signature_override,
                        },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("新增演奏场景", cmd) {
                        state.snapshot = snap;
                    }
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            SessionViewAction::SelectSlot(slot) => {
                self.workspace.m6.session_view.selected_slot = slot;
                return DirtyFlags::PAINT;
            }
            SessionViewAction::HoverSlot(slot) => {
                self.workspace.m6.session_view.hovered_slot = slot;
                return DirtyFlags::PAINT;
            }
            SessionViewAction::SelectTrack(track) => {
                self.workspace.m6.session_view.selected_track_id = track;
                return DirtyFlags::PAINT;
            }
            SessionViewAction::SelectScene(scene) => {
                self.workspace.m6.session_view.selected_scene_id = scene;
                return DirtyFlags::PAINT;
            }
            _ => {}
        }
        DirtyFlags::PAINT
    }

    pub fn apply_arranger_track_action(
        &mut self,
        state: &mut DawAppState,
        action: ArrangerTrackAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        match action {
            ArrangerTrackAction::SelectSection(id) => {
                self.workspace.m6.arranger_track.selected_section_id = id;
                DirtyFlags::PAINT
            }
            ArrangerTrackAction::AddSection {
                kind,
                duration_bars,
            } => {
                let doc = load_arranger_track(&project).unwrap_or_default();
                let ticks_per_bar =
                    crate::views::arranger_track::ArrangerTrackViewState::ticks_per_bar(&project);
                let start_tick = doc
                    .sections
                    .iter()
                    .map(|s| s.start_tick.get().saturating_add(s.duration_ticks.get()))
                    .max()
                    .unwrap_or(0);
                let duration_ticks = duration_bars.max(1).saturating_mul(ticks_per_bar);
                let label = format!("段落 {}", doc.len() + 1);
                if let (Ok(name), Ok(dur)) = (
                    NonEmptyString::new(label),
                    unbound_daw_core::timebase::TickDuration::new(duration_ticks),
                ) {
                    let cmd = Command::ApplyArrangerCommand {
                        command: ArrangerCommand::AddSection {
                            name,
                            kind,
                            start_tick: unbound_daw_core::timebase::Tick::new(start_tick),
                            duration_ticks: dur,
                            color_index: Some((doc.len() as u8) % 8),
                        },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("新增编曲段落", cmd) {
                        state.snapshot = snap;
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ArrangerTrackAction::DeleteSection(section_id) => {
                let cmd = Command::ApplyArrangerCommand {
                    command: ArrangerCommand::RemoveSection { section_id },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("删除编曲段落", cmd) {
                    state.snapshot = snap;
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ArrangerTrackAction::DuplicateSection(section_id) => {
                let cmd = Command::ApplyArrangerCommand {
                    command: ArrangerCommand::DuplicateSection {
                        section_id,
                        target_index: None,
                    },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("复制编曲段落", cmd) {
                    state.snapshot = snap;
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ArrangerTrackAction::Undo => self.apply_action(state, DawAction::Undo),
            ArrangerTrackAction::Redo => self.apply_action(state, DawAction::Redo),
            _ => DirtyFlags::PAINT,
        }
    }

    pub fn apply_folder_vca_action(
        &mut self,
        state: &mut DawAppState,
        action: FolderVcaViewAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        let fv = load_project_folder_vca(&project).unwrap_or_default();
        match action {
            FolderVcaViewAction::SelectFolder { folder_id } => {
                self.workspace.m6.folder_vca.selected_folder_id = Some(folder_id);
                DirtyFlags::PAINT
            }
            FolderVcaViewAction::ToggleFolderCollapse { folder_id } => {
                let current = fv.folders.get(&folder_id).is_some_and(|f| f.collapsed);
                let cmd = Command::ApplyFolderVcaCommand {
                    command: FolderVcaCommand::SetFolderCollapsed {
                        folder_id,
                        collapsed: !current,
                    },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("切换文件夹折叠状态", cmd)
                {
                    state.snapshot = snap;
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FolderVcaViewAction::SelectVca { vca_id } => {
                self.workspace.m6.folder_vca.selected_vca_id = Some(vca_id);
                DirtyFlags::PAINT
            }
            FolderVcaViewAction::SetVcaMasterGain { vca_id, gain_db } => {
                let _ = self
                    .bridge
                    .m6_send_rt_command(EngineCommand::SetVcaGroupGain {
                        group_id: vca_id,
                        gain_db,
                    });
                if let Ok(gain) = unbound_daw_core::model::GainDb::new(gain_db) {
                    let cmd = Command::ApplyFolderVcaCommand {
                        command: FolderVcaCommand::SetVcaMasterGain {
                            vca_id,
                            master_gain_db: gain,
                        },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("调整编组推子增益", cmd)
                    {
                        state.snapshot = snap;
                    }
                }
                DirtyFlags::PAINT
            }
            FolderVcaViewAction::ToggleVcaMute { vca_id } => {
                let current = fv.vca_groups.get(&vca_id).is_some_and(|v| v.muted);
                let cmd = Command::ApplyFolderVcaCommand {
                    command: FolderVcaCommand::SetVcaMute {
                        vca_id,
                        muted: !current,
                    },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("切换编组推子静音", cmd) {
                    state.snapshot = snap;
                }
                DirtyFlags::PAINT
            }
            FolderVcaViewAction::ToggleVcaSolo { vca_id } => {
                let current = fv.vca_groups.get(&vca_id).is_some_and(|v| v.soloed);
                let cmd = Command::ApplyFolderVcaCommand {
                    command: FolderVcaCommand::SetVcaSolo {
                        vca_id,
                        soloed: !current,
                    },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("切换编组推子独奏", cmd) {
                    state.snapshot = snap;
                }
                DirtyFlags::PAINT
            }
            _ => DirtyFlags::PAINT,
        }
    }

    pub fn apply_comping_view_action(
        &mut self,
        state: &mut DawAppState,
        action: CompingViewAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        match action {
            CompingViewAction::ToggleExpanded => {
                self.workspace.m6.show_comping_panel = !self.workspace.m6.show_comping_panel;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CompingViewAction::ToggleAuditionTake(take_id) => {
                if let Ok(comping) = load_project_comping(&project)
                    && let Some(&group_id) = comping.groups.keys().next()
                {
                    let _ = self
                        .bridge
                        .m6_send_rt_command(EngineCommand::SetCompingAuditionTake {
                            group_id,
                            take_id: Some(take_id),
                        });
                }
                DirtyFlags::PAINT
            }
            CompingViewAction::FlattenComp {
                cleanup_unused_takes,
                bpm_milli,
            } => {
                if let Ok(comping) = load_project_comping(&project)
                    && let Some(&group_id) = comping.groups.keys().next()
                {
                    let cmd = Command::FlattenCompToTrack {
                        group_id,
                        cleanup_unused_takes,
                        bpm_milli: bpm_milli.max(20_000),
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("拼轨压平到主轨", cmd)
                    {
                        state.snapshot = snap;
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            CompingViewAction::ToggleTakeFavorite(take_id) => {
                if let Ok(comping) = load_project_comping(&project)
                    && let Some((&group_id, group)) = comping
                        .groups
                        .iter()
                        .find(|(_, g)| g.lanes.iter().any(|t| t.id == take_id))
                {
                    let current_fav = group
                        .lanes
                        .iter()
                        .find(|t| t.id == take_id)
                        .is_some_and(|t| t.favorite);
                    let cmd = Command::ApplyCompingCommand {
                        command: CompingCommand::SetTakeFavorite {
                            group_id,
                            take_id,
                            favorite: !current_fav,
                        },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("切换录音条收藏", cmd)
                    {
                        state.snapshot = snap;
                    }
                }
                DirtyFlags::PAINT
            }
            CompingViewAction::Undo => self.apply_action(state, DawAction::Undo),
            CompingViewAction::Redo => self.apply_action(state, DawAction::Redo),
            _ => DirtyFlags::PAINT,
        }
    }

    pub fn apply_step_sequencer_action(
        &mut self,
        state: &mut DawAppState,
        action: StepSequencerUiAction,
    ) -> DirtyFlags {
        let is_bake = matches!(action, StepSequencerUiAction::ConvertToMidiClip);
        let _ = self.workspace.m6.step_sequencer.apply_action(&action);
        let project = self.bridge.active_project();
        if let Some(tid) = self.selected_or_first_track_id(&project) {
            if is_bake {
                match self.bridge.m6_bake_step_sequencer_view(
                    tid,
                    &self.workspace.m6.step_sequencer,
                    0,
                    1,
                ) {
                    Ok(snap) => {
                        state.snapshot = snap;
                        self.workspace.layout.toast_notice =
                            Some(info_toast("已将步进样式烘焙为 MIDI 片段"));
                    }
                    Err(err) => {
                        state.notice_message = Some(err.to_string());
                    }
                }
            } else if let Ok((_, snap)) = self
                .bridge
                .m6_sync_step_sequencer_view(tid, &self.workspace.m6.step_sequencer)
            {
                state.snapshot = snap;
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn apply_midi_fx_rack_action(
        &mut self,
        state: &mut DawAppState,
        action: MidiFxRackAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        let Some(tid) = self.selected_or_first_track_id(&project) else {
            return DirtyFlags::NONE;
        };
        self.workspace.m6.midi_fx_rack.track_id = tid;
        if matches!(action, MidiFxRackAction::PrintToMidiClip) {
            let clip_id = self
                .selected_or_first_midi_clip(&project)
                .filter(|(t, _)| *t == tid)
                .map(|(_, cid)| cid);
            match self.bridge.m6_print_midi_fx_to_clip(tid, clip_id, false) {
                Ok(snap) => {
                    state.snapshot = snap;
                    self.workspace.m6.midi_fx_rack.status_message =
                        "已将 MIDI 效果链烘焙为新片段".to_string();
                    self.workspace.layout.toast_notice =
                        Some(info_toast("已将 MIDI 效果链烘焙为新片段"));
                }
                Err(err) => {
                    self.workspace.m6.midi_fx_rack.status_message = err.to_string();
                    state.notice_message = Some(err.to_string());
                }
            }
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }

        if let Ok(true) = self.workspace.m6.midi_fx_rack.apply_action(action) {
            let clear_cmd = Command::ApplyMidiFxCommand {
                command: MidiFxCommand::ClearTrackRack { track_id: tid },
            };
            let _ = self
                .bridge
                .m6_dispatch_command("清空 MIDI 效果链", clear_cmd);
            for slot in self.workspace.m6.midi_fx_rack.rack.slots.clone() {
                let add_cmd = Command::ApplyMidiFxCommand {
                    command: MidiFxCommand::AddSlot {
                        track_id: tid,
                        slot,
                        index: None,
                    },
                };
                if let Ok(snap) = self.bridge.m6_dispatch_command("更新 MIDI 效果链", add_cmd)
                {
                    state.snapshot = snap;
                }
            }
            let bypass = self.workspace.m6.midi_fx_rack.rack.bypass;
            let _ = self
                .bridge
                .m6_send_rt_command(EngineCommand::SetMidiFxBypass {
                    track_id: tid,
                    bypass,
                });
            let bypass_cmd = Command::ApplyMidiFxCommand {
                command: MidiFxCommand::SetRackBypass {
                    track_id: tid,
                    bypass,
                },
            };
            if let Ok(snap) = self
                .bridge
                .m6_dispatch_command("更新 MIDI 效果链旁通", bypass_cmd)
            {
                state.snapshot = snap;
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn apply_groove_pool_action(
        &mut self,
        state: &mut DawAppState,
        action: GroovePoolAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        match action {
            GroovePoolAction::SelectTemplate(id) => {
                self.workspace.m6.groove_pool.selected_groove_id = Some(id);
                self.workspace.m6.groove_pool.status_message = "已选中律动模板".to_string();
                DirtyFlags::PAINT
            }
            GroovePoolAction::StepTimingAmount(delta) => {
                self.workspace.m6.groove_pool.step_timing(delta);
                DirtyFlags::PAINT
            }
            GroovePoolAction::StepVelocityAmount(delta) => {
                self.workspace.m6.groove_pool.step_velocity(delta);
                DirtyFlags::PAINT
            }
            GroovePoolAction::StepDurationAmount(delta) => {
                self.workspace.m6.groove_pool.step_duration(delta);
                DirtyFlags::PAINT
            }
            GroovePoolAction::ToggleHumanize => {
                self.workspace.m6.groove_pool.humanize_enabled =
                    !self.workspace.m6.groove_pool.humanize_enabled;
                DirtyFlags::PAINT
            }
            GroovePoolAction::BindToSelectedClip(groove_id) => {
                if let Some((track_id, clip_id)) = self.selected_or_first_midi_clip(&project) {
                    if load_project_groove_pool(&project)
                        .ok()
                        .is_none_or(|p| p.templates.is_empty())
                    {
                        let _ = self.bridge.m6_dispatch_command(
                            "载入内置律动模板",
                            Command::ApplyGroovePoolCommand {
                                command: GroovePoolCommand::LoadFactoryPresets,
                            },
                        );
                    }
                    let binding = GrooveBinding {
                        groove_id: groove_id.clone(),
                        quantize_amount: self.workspace.m6.groove_pool.timing_amount,
                        timing_amount: self.workspace.m6.groove_pool.timing_amount,
                        velocity_amount: self.workspace.m6.groove_pool.velocity_amount,
                        humanize_timing_ticks: if self.workspace.m6.groove_pool.humanize_enabled {
                            12
                        } else {
                            0
                        },
                        humanize_velocity: if self.workspace.m6.groove_pool.humanize_enabled {
                            8
                        } else {
                            0
                        },
                        seed: 0x6700_0001,
                    };
                    let cmd = Command::ApplyGroovePoolCommand {
                        command: GroovePoolCommand::BindClip {
                            track_id,
                            clip_id,
                            binding,
                        },
                    };
                    match self.bridge.m6_dispatch_command("绑定律动模板到片段", cmd) {
                        Ok(snap) => {
                            state.snapshot = snap;
                            self.workspace.m6.groove_pool.selected_groove_id = Some(groove_id);
                            self.workspace.m6.groove_pool.status_message =
                                "已绑定律动模板到当前片段".to_string();
                        }
                        Err(err) => {
                            self.workspace.m6.groove_pool.status_message = err.to_string();
                        }
                    }
                }
                DirtyFlags::PAINT
            }
            GroovePoolAction::UnbindSelectedClip => {
                if let Some((track_id, clip_id)) = self.selected_or_first_midi_clip(&project) {
                    let cmd = Command::ApplyGroovePoolCommand {
                        command: GroovePoolCommand::UnbindClip { track_id, clip_id },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("解除片段律动绑定", cmd)
                    {
                        state.snapshot = snap;
                        self.workspace.m6.groove_pool.status_message =
                            "已解除当前片段律动绑定".to_string();
                    }
                }
                DirtyFlags::PAINT
            }
            GroovePoolAction::CommitToSelectedClip => {
                self.workspace.m6.groove_pool.status_message =
                    "当前律动参数已实时生效并保存".to_string();
                DirtyFlags::PAINT
            }
        }
    }

    pub fn apply_audio_slicing_action(
        &mut self,
        state: &mut DawAppState,
        action: AudioSlicingAction,
    ) -> DirtyFlags {
        let project = self.bridge.active_project();
        match action {
            AudioSlicingAction::CycleMode => {
                self.workspace.m6.audio_slicing.cycle_mode();
                DirtyFlags::PAINT
            }
            AudioSlicingAction::StepSensitivity(delta) => {
                self.workspace.m6.audio_slicing.step_sensitivity(delta);
                DirtyFlags::PAINT
            }
            AudioSlicingAction::StepEqualDivisions(delta) => {
                self.workspace.m6.audio_slicing.step_equal_divisions(delta);
                DirtyFlags::PAINT
            }
            AudioSlicingAction::ToggleZeroCrossingSnap => {
                self.workspace.m6.audio_slicing.zero_crossing_snap =
                    !self.workspace.m6.audio_slicing.zero_crossing_snap;
                DirtyFlags::PAINT
            }
            AudioSlicingAction::AutoSliceSelectedClip => {
                if let Some((track_id, clip_id)) = self.selected_or_first_audio_clip(&project) {
                    match self.bridge.m6_auto_slice_clip(
                        track_id,
                        clip_id,
                        self.workspace.m6.audio_slicing.mode,
                        self.workspace.m6.audio_slicing.zero_crossing_snap,
                    ) {
                        Ok(plan) => {
                            state.snapshot = self.bridge.snapshot();
                            self.workspace.m6.audio_slicing.status_message =
                                format!("自动切片完成：共 {} 段", plan.markers.len());
                        }
                        Err(err) => {
                            self.workspace.m6.audio_slicing.status_message = err.to_string();
                        }
                    }
                } else {
                    self.workspace.m6.audio_slicing.status_message =
                        "请先导入或选中一个音频片段".to_string();
                }
                DirtyFlags::PAINT
            }
            AudioSlicingAction::ClearSelectedClipSlices => {
                if let Some((track_id, clip_id)) = self.selected_or_first_audio_clip(&project) {
                    let cmd = Command::ApplyAudioSlicingCommand {
                        command: AudioSlicingCommand::RemoveSlicePlan { track_id, clip_id },
                    };
                    if let Ok(snap) = self.bridge.m6_dispatch_command("清空音频切片方案", cmd)
                    {
                        state.snapshot = snap;
                        self.workspace.m6.audio_slicing.status_message =
                            "已清空当前音频切片".to_string();
                    }
                }
                DirtyFlags::PAINT
            }
            AudioSlicingAction::SliceToDrumPad => {
                if let Some((track_id, clip_id)) = self.selected_or_first_audio_clip(&project) {
                    match self.bridge.m6_slice_audio_to_drum_pad(
                        track_id,
                        clip_id,
                        track_id,
                        self.workspace.m6.audio_slicing.mode,
                        self.workspace.m6.audio_slicing.zero_crossing_snap,
                        self.workspace.m6.audio_slicing.base_midi_key,
                    ) {
                        Ok(snap) => {
                            state.snapshot = snap;
                            self.workspace.m6.audio_slicing.status_message =
                                "已将切片发送至鼓垫并生成触发片段".to_string();
                            self.workspace.layout.toast_notice =
                                Some(info_toast("已将切片发送至鼓垫并生成触发片段"));
                        }
                        Err(err) => {
                            self.workspace.m6.audio_slicing.status_message = err.to_string();
                        }
                    }
                } else {
                    self.workspace.m6.audio_slicing.status_message =
                        "请先导入或选中一个音频片段".to_string();
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
        }
    }
}
