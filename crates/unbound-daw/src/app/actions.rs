use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::autosave::RecoveryAction;
use unbound_daw_core::bus::Actor;
use unbound_ui::theme::ThemeKind;

use crate::app::{DawApp, DawAppState};
use crate::bridge::{
    DEFAULT_SOUND_MATCH_ITERATIONS, ExportState, UiEngineCommand, format_export_toast_detail,
};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::views::DawAction;
use crate::views::layout::{BottomDrawerTab, ToastNotice};
use crate::views::viewmodel::{WorkspaceAction, compile_workspace_action};
use crate::views::whitebox::default_synth_param;

impl DawApp {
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
                    let detailed = self.bridge.last_detailed_export_report();
                    let detail = format_export_toast_detail(*bytes, detailed.as_ref());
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
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSoundMatchTab => {
                self.workspace.layout.select_sound_match_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAutoMixTab => {
                self.workspace.layout.select_automix_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ToggleBottomDrawer => {
                self.workspace.layout.toggle_bottom_drawer();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetBottomDrawerHeight(height) => {
                self.workspace.layout.resize_bottom_drawer(height);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ToggleRightInspector => {
                self.workspace.layout.toggle_right_inspector();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetTimelineQuantize(grid) => {
                self.workspace.timeline.quantize_grid = grid;
                DirtyFlags::PAINT
            }
            WorkspaceAction::SetPianoRollQuantize(grid) => {
                self.workspace.piano_roll.quantize_grid = grid;
                DirtyFlags::PAINT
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
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectClip { track_id, clip_id } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                self.workspace.timeline.selected_clip_id = Some(clip_id);
                DirtyFlags::PAINT
            }
            WorkspaceAction::SeekTick(tick) => {
                let _ = self.dispatch_bridge(state, UiEngineCommand::SeekTick(tick));
                DirtyFlags::PAINT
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
                DirtyFlags::PAINT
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
                DirtyFlags::PAINT
            }
            WorkspaceAction::SetSynthParamFine { key, value } => {
                self.apply_action(state, DawAction::SetSynthParam { key, value })
            }
            WorkspaceAction::ResetSynthParam { key } => {
                let value = default_synth_param(key);
                self.apply_action(state, DawAction::SetSynthParam { key, value })
            }
            WorkspaceAction::InspectFxNode { track_id, .. } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(state, UiEngineCommand::SelectTrack(idx));
                }
                self.workspace
                    .layout
                    .select_bottom_tab(BottomDrawerTab::Whitebox);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ToggleDiffGhostOverlay => {
                self.diff_ghost_hidden = !self.diff_ghost_hidden;
                self.sync_workspace_from_bridge();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::OpenCollabDiff => self.handle_open_collab_diff(state),
            WorkspaceAction::ToggleCollabAbPreview => self.handle_toggle_collab_ab_preview(state),
            WorkspaceAction::RollbackLastCollab => self.handle_rollback_last_collab(state),
            WorkspaceAction::ToggleAutomationOverlay => {
                self.workspace.timeline.automation.toggle_visible();
                if self.workspace.timeline.automation.visible
                    && self
                        .workspace
                        .timeline
                        .automation
                        .selected_lane_id
                        .is_none()
                {
                    let project = self.bridge.active_project();
                    self.workspace.timeline.automation.selected_lane_id =
                        project.automation_lanes.keys().next().copied();
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAutomationLane { lane_id } => {
                if lane_id.is_some() {
                    self.workspace.timeline.automation.visible = true;
                }
                self.workspace.timeline.automation.select_lane(lane_id);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ImportReferenceAudio => self.handle_import_reference_audio(state),
            WorkspaceAction::StartAudioToPatch { track_id } => {
                self.handle_start_audio_to_patch(state, track_id)
            }
            WorkspaceAction::StopAudioToPatch => self.handle_rollback_audio_to_patch(state),
            WorkspaceAction::SelectAudioToPatchCandidate { candidate_index } => self
                .handle_preview_audio_to_patch(
                    state,
                    AudioToPatchPreviewMode::CandidatePatch,
                    Some(candidate_index),
                ),
            WorkspaceAction::SetAudioToPatchPreviewMode(mode) => {
                self.handle_preview_audio_to_patch(state, mode, None)
            }
            WorkspaceAction::ApplyAudioToPatchCandidate { candidate_index } => {
                self.handle_apply_audio_to_patch(state, Some(candidate_index))
            }
            WorkspaceAction::RollbackAudioToPatch => self.handle_rollback_audio_to_patch(state),
            WorkspaceAction::StartAutoMix => self.handle_start_automix(state),
            WorkspaceAction::SetAutoMixPreviewSlot {
                slot,
                candidate_index,
            } => self.handle_preview_automix(state, slot, candidate_index),
            WorkspaceAction::ApplyAutoMixCandidate { candidate_index } => {
                self.handle_apply_automix(state, candidate_index)
            }
            WorkspaceAction::RollbackAutoMix => self.handle_rollback_automix(state),
            WorkspaceAction::TriggerRecoveryAction(action) => {
                self.handle_recovery_action(state, action)
            }
            WorkspaceAction::ToggleMidiRecord => {
                let project = self.bridge.active_project();
                let track_id = self
                    .workspace
                    .timeline
                    .selected_track_id
                    .or_else(|| project.tracks.keys().next().copied());
                if let Some(tid) = track_id {
                    match self.bridge.toggle_midi_record(tid) {
                        Ok(snap) => {
                            self.workspace.midi_recording = Some(snap);
                            state.snapshot = self.bridge.snapshot();
                            self.sync_workspace_from_bridge();
                        }
                        Err(err) => {
                            state.notice_message = Some(err.to_string());
                        }
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetMidiRecordMode(mode) => {
                self.workspace.midi_recording = Some(self.bridge.set_midi_record_mode(mode));
                DirtyFlags::PAINT
            }
            WorkspaceAction::CycleMidiInputPort => {
                self.workspace.midi_recording = Some(self.bridge.cycle_midi_input_port());
                DirtyFlags::PAINT
            }
            WorkspaceAction::RequestOpenProject => self.handle_request_open_project(state),
            WorkspaceAction::RequestSaveProject => self.handle_request_save_project(state),
            WorkspaceAction::CycleAudioInputDevice => self.handle_cycle_audio_input_device(),
            WorkspaceAction::SetTextInputFocus { widget_key, kind } => {
                self.handle_set_text_input_focus(widget_key, kind)
            }
            ref tx_action => {
                let is_ensure_lane =
                    matches!(tx_action, WorkspaceAction::EnsureTrackAutomationLane { .. });
                let project = self.bridge.active_project();
                match compile_workspace_action(&project, tx_action, Actor::Human) {
                    Ok(Some(tx)) => match self.bridge.dispatch_transaction(tx) {
                        Ok(snapshot) => {
                            state.snapshot = snapshot;
                            self.workspace.project_bundle.mark_dirty();
                            if is_ensure_lane {
                                self.workspace.timeline.automation.visible = true;
                                let updated = self.bridge.active_project();
                                self.workspace.timeline.automation.selected_lane_id =
                                    updated.automation_lanes.keys().last().copied();
                            }
                            self.sync_workspace_from_bridge();
                        }
                        Err(err) => {
                            state.notice_message = Some(err.to_string());
                        }
                    },
                    Ok(None) => {
                        if is_ensure_lane {
                            self.workspace.timeline.automation.visible = true;
                        }
                    }
                    Err(err) => {
                        state.notice_message = Some(err.to_string());
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
        }
    }

    fn handle_import_reference_audio(&mut self, state: &mut DawAppState) -> DirtyFlags {
        let candidate_path = state.export_dir.join(DEFAULT_EXPORT_FILE_NAME);
        if !candidate_path.exists() {
            let _ = self.bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: state.export_dir.clone(),
                file_name: DEFAULT_EXPORT_FILE_NAME.to_string(),
            });
        }
        match self.bridge.import_reference_wav_path(&candidate_path) {
            Ok(meta) => {
                self.workspace.layout.select_sound_match_tab();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("已导入参考音频：{}", meta.file_name),
                    detail: Some(format!(
                        "{:.1}s · {} Hz",
                        meta.duration_secs, meta.original_sample_rate_hz
                    )),
                    is_error: false,
                });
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

    fn handle_start_audio_to_patch(
        &mut self,
        state: &mut DawAppState,
        track_id: unbound_daw_core::id::TrackId,
    ) -> DirtyFlags {
        match self
            .bridge
            .audio_to_patch_start(track_id, None, DEFAULT_SOUND_MATCH_ITERATIONS, true)
        {
            Ok(snap) => {
                state.snapshot = self.bridge.snapshot();
                self.workspace.layout.select_sound_match_tab();
                self.workspace.audio_to_patch = Some(snap);
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "音色匹配寻优已完成".to_string(),
                    detail: Some("可切换 A/B 试听并一键应用最优候选".to_string()),
                    is_error: false,
                });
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

    fn handle_preview_audio_to_patch(
        &mut self,
        state: &mut DawAppState,
        mode: AudioToPatchPreviewMode,
        candidate_index: Option<usize>,
    ) -> DirtyFlags {
        match self.bridge.audio_to_patch_preview(mode, candidate_index) {
            Ok(snap) => {
                state.snapshot = self.bridge.snapshot();
                self.workspace.audio_to_patch = Some(snap);
                self.sync_workspace_from_bridge();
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

    fn handle_apply_audio_to_patch(
        &mut self,
        state: &mut DawAppState,
        candidate_index: Option<usize>,
    ) -> DirtyFlags {
        match self.bridge.audio_to_patch_apply(candidate_index) {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "已应用音色匹配参数".to_string(),
                    detail: Some("支持随时点击一键回滚恢复原音色".to_string()),
                    is_error: false,
                });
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

    fn handle_rollback_audio_to_patch(&mut self, state: &mut DawAppState) -> DirtyFlags {
        match self.bridge.audio_to_patch_rollback() {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "已回滚至匹配前原始音色".to_string(),
                    detail: None,
                    is_error: false,
                });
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

    fn handle_recovery_action(
        &mut self,
        state: &mut DawAppState,
        action: RecoveryAction,
    ) -> DirtyFlags {
        match self.bridge.apply_startup_recovery(action) {
            Ok(maybe_snap) => {
                self.workspace.recovery_candidate = None;
                if let Some(snap) = maybe_snap {
                    state.snapshot = snap;
                }
                self.sync_workspace_from_bridge();
                let msg = match action {
                    RecoveryAction::Recover => "已从自动保存恢复工程",
                    RecoveryAction::Discard => "已忽略自动保存快照",
                    RecoveryAction::KeepBackup => "已备份快照并启动空工程",
                };
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: msg.to_string(),
                    detail: None,
                    is_error: false,
                });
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
}
