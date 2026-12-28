use unbound_app::prelude::{AppKey, DirtyFlags, Modifiers};

use crate::app::{DawApp, DawAppState};
use crate::bridge::UiEngineCommand;
use crate::views::DawAction;
use crate::views::file_dialog::{FileDialogKind, FileDialogOutcome, FileDialogRequest};
use crate::views::layout::{BottomDrawerTab, ToastNotice};
use crate::views::shortcuts::{
    ShortcutCommand, ShortcutKey, ShortcutModifiers, build_shortcut_context,
    resolve_global_shortcut,
};
use crate::views::viewmodel::{MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, WorkspaceAction};

fn map_app_key(key: AppKey) -> Option<ShortcutKey> {
    match key {
        AppKey::Space => Some(ShortcutKey::Space),
        AppKey::Escape => Some(ShortcutKey::Escape),
        AppKey::Delete => Some(ShortcutKey::Delete),
        AppKey::Backspace => Some(ShortcutKey::Backspace),
        AppKey::Character('+' | '=') => Some(ShortcutKey::Plus),
        AppKey::Character('-' | '_') => Some(ShortcutKey::Minus),
        AppKey::Character('1') => Some(ShortcutKey::Digit1),
        AppKey::Character('2') => Some(ShortcutKey::Digit2),
        AppKey::Character('3') => Some(ShortcutKey::Digit3),
        AppKey::Character('4') => Some(ShortcutKey::Digit4),
        AppKey::Character('a' | 'A') => Some(ShortcutKey::KeyA),
        AppKey::Character('e' | 'E') => Some(ShortcutKey::KeyE),
        AppKey::Character('i' | 'I') => Some(ShortcutKey::KeyI),
        AppKey::Character('l' | 'L') => Some(ShortcutKey::KeyL),
        AppKey::Character('m' | 'M') => Some(ShortcutKey::KeyM),
        AppKey::Character('o' | 'O') => Some(ShortcutKey::KeyO),
        AppKey::Character('r' | 'R') => Some(ShortcutKey::KeyR),
        AppKey::Character('s' | 'S') => Some(ShortcutKey::KeyS),
        AppKey::Character('y' | 'Y') => Some(ShortcutKey::KeyY),
        AppKey::Character('z' | 'Z') => Some(ShortcutKey::KeyZ),
        _ => None,
    }
}

impl DawApp {
    pub fn handle_key_shortcut(
        &mut self,
        state: &mut DawAppState,
        key: AppKey,
        modifiers: Modifiers,
    ) -> DirtyFlags {
        if !self.workspace.text_input_focus.is_text_input_focused() {
            match key {
                AppKey::Undo => return self.apply_action(state, DawAction::Undo),
                AppKey::Redo => return self.apply_action(state, DawAction::Redo),
                _ => {}
            }
        }

        let Some(shortcut_key) = map_app_key(key) else {
            return DirtyFlags::NONE;
        };
        let shortcut_mods = ShortcutModifiers::from_platform(
            modifiers.ctrl,
            modifiers.meta,
            modifiers.shift,
            modifiers.alt,
        );
        let ctx = build_shortcut_context(
            &self.workspace.text_input_focus,
            self.workspace.timeline.selected_clip_id.is_some(),
            self.workspace
                .timeline
                .automation
                .selected_point_id
                .is_some(),
            self.workspace
                .midi_recording
                .as_ref()
                .is_some_and(|s| s.is_recording()),
        );

        let Some(cmd) = resolve_global_shortcut(shortcut_key, shortcut_mods, ctx) else {
            return DirtyFlags::NONE;
        };
        self.execute_shortcut_command(state, cmd)
    }

    pub fn execute_shortcut_command(
        &mut self,
        state: &mut DawAppState,
        command: ShortcutCommand,
    ) -> DirtyFlags {
        match command {
            ShortcutCommand::TogglePlayStop => self.apply_action(state, DawAction::TogglePlay),
            ShortcutCommand::StopTransport => self.apply_action(state, DawAction::Stop),
            ShortcutCommand::ToggleRecord => {
                self.apply_workspace_action(state, WorkspaceAction::ToggleMidiRecord)
            }
            ShortcutCommand::ToggleLoop => self.apply_action(state, DawAction::ToggleLoop),
            ShortcutCommand::ToggleAutomationOverlay => {
                self.apply_workspace_action(state, WorkspaceAction::ToggleAutomationOverlay)
            }
            ShortcutCommand::ToggleSnapToGrid => {
                self.workspace.timeline.snap_enabled = !self.workspace.timeline.snap_enabled;
                DirtyFlags::PAINT
            }
            ShortcutCommand::Undo => self.apply_action(state, DawAction::Undo),
            ShortcutCommand::Redo => self.apply_action(state, DawAction::Redo),
            ShortcutCommand::ZoomInTimeline => {
                self.workspace.timeline.pixels_per_tick = (self.workspace.timeline.pixels_per_tick
                    * 1.25)
                    .clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ShortcutCommand::ZoomOutTimeline => {
                self.workspace.timeline.pixels_per_tick = (self.workspace.timeline.pixels_per_tick
                    / 1.25)
                    .clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ShortcutCommand::SelectDrawerTab(idx) => match idx {
                0 => self.apply_workspace_action(
                    state,
                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::PianoRoll),
                ),
                1 => self.apply_workspace_action(
                    state,
                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::Mixer),
                ),
                2 => self.apply_workspace_action(
                    state,
                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::Whitebox),
                ),
                _ => self.apply_workspace_action(state, WorkspaceAction::SelectSoundMatchTab),
            },
            ShortcutCommand::DeleteSelection => {
                if let (Some(lane_id), Some(point_id)) = (
                    self.workspace.timeline.automation.selected_lane_id,
                    self.workspace.timeline.automation.selected_point_id,
                ) {
                    return self.apply_workspace_action(
                        state,
                        WorkspaceAction::RemoveAutomationPoint { lane_id, point_id },
                    );
                }
                if let (Some(track_id), Some(clip_id)) = (
                    self.workspace.timeline.selected_track_id,
                    self.workspace.timeline.selected_clip_id,
                ) {
                    return self.apply_workspace_action(
                        state,
                        WorkspaceAction::RemoveMidiClip { track_id, clip_id },
                    );
                }
                DirtyFlags::NONE
            }
            ShortcutCommand::OpenProjectDialog => {
                self.run_file_dialog(state, FileDialogKind::OpenProject)
            }
            ShortcutCommand::SaveProjectDialog => {
                self.run_file_dialog(state, FileDialogKind::SaveProject)
            }
            ShortcutCommand::ImportMidiDialog => {
                self.run_file_dialog(state, FileDialogKind::ImportMidi)
            }
            ShortcutCommand::ImportAudioDialog => {
                self.run_file_dialog(state, FileDialogKind::ImportAudio)
            }
            ShortcutCommand::ExportWavDialog => {
                self.run_file_dialog(state, FileDialogKind::ExportWav)
            }
            ShortcutCommand::CancelActiveEdit => {
                let _ = self
                    .workspace
                    .text_input_focus
                    .apply_shortcut_command(ShortcutCommand::CancelActiveEdit);
                self.workspace.timeline.drag_preview = None;
                self.workspace.timeline.loop_drag_preview = None;
                self.workspace.piano_roll.note_drag = None;
                self.workspace.piano_roll.marquee = None;
                DirtyFlags::PAINT
            }
        }
    }

    pub fn run_file_dialog(&mut self, state: &mut DawAppState, kind: FileDialogKind) -> DirtyFlags {
        let request = FileDialogRequest::for_kind(kind).with_initial_dir(state.export_dir.clone());
        match self.file_dialog.pick_file(&request) {
            FileDialogOutcome::Selected(path) => {
                let res = match kind {
                    FileDialogKind::ImportMidi => self
                        .bridge
                        .import_smf(&path)
                        .map(|_| self.bridge.snapshot()),
                    FileDialogKind::ExportMidi => {
                        let dir = path
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .unwrap_or(&state.export_dir);
                        let file_name = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("unbound-daw-export.mid");
                        self.bridge
                            .export_smf(dir, file_name)
                            .map(|_| self.bridge.snapshot())
                    }
                    FileDialogKind::ImportAudio => {
                        let project = self.bridge.active_project();
                        let track_id = self
                            .workspace
                            .timeline
                            .selected_track_id
                            .or_else(|| project.tracks.keys().next().copied());
                        if let Some(tid) = track_id {
                            self.bridge
                                .import_audio_clip_wav(tid, &path, state.snapshot.playhead_tick)
                                .map(|_| self.bridge.snapshot())
                        } else {
                            Ok(self.bridge.snapshot())
                        }
                    }
                    FileDialogKind::ExportWav => {
                        let dir = path
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .unwrap_or(&state.export_dir)
                            .to_path_buf();
                        let file_name = path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("unbound-daw-mixdown.wav")
                            .to_string();
                        self.bridge.dispatch(UiEngineCommand::ExportWav {
                            output_dir: dir,
                            file_name,
                        })
                    }
                    FileDialogKind::OpenProject => {
                        return self.handle_open_project_bundle_path(state, &path);
                    }
                    FileDialogKind::SaveProject => {
                        return self.handle_save_project_bundle_path(state, &path);
                    }
                };
                match res {
                    Ok(snapshot) => {
                        state.snapshot = snapshot;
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
            }
            FileDialogOutcome::Cancelled => {}
            FileDialogOutcome::Unavailable(reason) => {
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: reason,
                    detail: None,
                    is_error: true,
                });
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}
