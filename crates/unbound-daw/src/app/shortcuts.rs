use unbound_app::prelude::{AppKey, DirtyFlags, Modifiers};

use crate::app::{DawApp, DawAppState};
use crate::bridge::UiEngineCommand;
use crate::views::command_palette::{
    CommandPaletteAction, CommandPaletteMode, PaletteKeyInput, PaletteKeyModifiers,
};
use crate::views::file_dialog::{FileDialogKind, FileDialogOutcome, FileDialogRequest};
use crate::views::layout::{BottomDrawerTab, ToastNotice};
use crate::views::shortcuts::{
    ShortcutCommand, ShortcutKey, ShortcutModifiers, build_shortcut_context,
    resolve_global_shortcut,
};
use crate::views::timeline_clip_ops::{
    ContextMenuKeyOutcome, ContextMenuNavKey, handle_context_menu_key,
};
use crate::views::timeline_nav::TimelineNavAction;
use crate::views::track_header_pro::{PopoverNavKey, TrackHeaderProAction};
use crate::views::viewmodel::{
    DEFAULT_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, WorkspaceAction,
};
use crate::views::{ActiveWorkspacePane, DawAction, KEY_CLIP_RENAME_INPUT};

fn map_app_key(key: AppKey) -> Option<ShortcutKey> {
    match key {
        AppKey::Space => Some(ShortcutKey::Space),
        AppKey::Tab => Some(ShortcutKey::Tab),
        AppKey::Escape => Some(ShortcutKey::Escape),
        AppKey::Delete => Some(ShortcutKey::Delete),
        AppKey::Backspace => Some(ShortcutKey::Backspace),
        AppKey::Enter => Some(ShortcutKey::Enter),
        AppKey::Up => Some(ShortcutKey::ArrowUp),
        AppKey::Down => Some(ShortcutKey::ArrowDown),
        AppKey::Left => Some(ShortcutKey::ArrowLeft),
        AppKey::Right => Some(ShortcutKey::ArrowRight),
        AppKey::PageUp => Some(ShortcutKey::PageUp),
        AppKey::PageDown => Some(ShortcutKey::PageDown),
        AppKey::Home => Some(ShortcutKey::Home),
        AppKey::End => Some(ShortcutKey::End),
        AppKey::F(1) => Some(ShortcutKey::F1),
        AppKey::F(2) => Some(ShortcutKey::F2),
        AppKey::Character('+' | '=') => Some(ShortcutKey::Plus),
        AppKey::Character('-' | '_') => Some(ShortcutKey::Minus),
        AppKey::Character('?') => Some(ShortcutKey::Question),
        AppKey::Character('0') => Some(ShortcutKey::Digit0),
        AppKey::Character('1') => Some(ShortcutKey::Digit1),
        AppKey::Character('2') => Some(ShortcutKey::Digit2),
        AppKey::Character('3') => Some(ShortcutKey::Digit3),
        AppKey::Character('4') => Some(ShortcutKey::Digit4),
        AppKey::Character('a' | 'A') => Some(ShortcutKey::KeyA),
        AppKey::Character('d' | 'D') => Some(ShortcutKey::KeyD),
        AppKey::Character('e' | 'E') => Some(ShortcutKey::KeyE),
        AppKey::Character('g' | 'G') => Some(ShortcutKey::KeyG),
        AppKey::Character('i' | 'I') => Some(ShortcutKey::KeyI),
        AppKey::Character('k' | 'K') => Some(ShortcutKey::KeyK),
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

fn map_palette_key(key: AppKey) -> Option<PaletteKeyInput> {
    match key {
        AppKey::Escape => Some(PaletteKeyInput::Escape),
        AppKey::Enter => Some(PaletteKeyInput::Enter),
        AppKey::Backspace => Some(PaletteKeyInput::Backspace),
        AppKey::Up => Some(PaletteKeyInput::Up),
        AppKey::Down => Some(PaletteKeyInput::Down),
        AppKey::PageUp => Some(PaletteKeyInput::PageUp),
        AppKey::PageDown => Some(PaletteKeyInput::PageDown),
        AppKey::Home => Some(PaletteKeyInput::Home),
        AppKey::End => Some(PaletteKeyInput::End),
        AppKey::Tab => Some(PaletteKeyInput::Tab),
        AppKey::F(1) => Some(PaletteKeyInput::F1),
        AppKey::Space => Some(PaletteKeyInput::Char(' ')),
        AppKey::Character(ch) => Some(PaletteKeyInput::Char(ch)),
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
        if self.workspace.command_palette.mode != CommandPaletteMode::Closed {
            if let Some(pk) = map_palette_key(key) {
                let pmods = PaletteKeyModifiers {
                    primary: modifiers.ctrl || modifiers.meta,
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                };
                let outcome = self.workspace.command_palette.handle_key_input(
                    pk,
                    pmods,
                    &mut self.workspace.text_input_focus,
                );
                let mut dirty = if outcome.changed {
                    DirtyFlags::PAINT | DirtyFlags::LAYOUT
                } else {
                    DirtyFlags::NONE
                };
                if let Some(target) = outcome.executed {
                    dirty |= self.route_command_palette_target(state, target);
                }
                return dirty;
            }
            return DirtyFlags::NONE;
        }

        let text_input_focused = self.workspace.text_input_focus.is_text_input_focused();
        if text_input_focused && !(modifiers.ctrl || modifiers.meta) && key != AppKey::Escape {
            return DirtyFlags::NONE;
        }
        if key == AppKey::Escape && self.workspace.layout.has_open_m8_modal() {
            self.workspace.layout.close_all_m8_modals();
            return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
        }
        if (modifiers.ctrl || modifiers.meta)
            && !modifiers.shift
            && !modifiers.alt
            && key == AppKey::Character(',')
        {
            return self.open_hardware_prefs_modal();
        }

        if !text_input_focused && self.workspace.timeline_clip_ops.context_menu.open {
            let nav = match key {
                AppKey::Up => Some(ContextMenuNavKey::Up),
                AppKey::Down => Some(ContextMenuNavKey::Down),
                AppKey::Enter => Some(ContextMenuNavKey::Enter),
                AppKey::Escape => Some(ContextMenuNavKey::Escape),
                _ => None,
            };
            if let Some(nav_key) = nav {
                let project = self.bridge.active_project();
                let outcome = handle_context_menu_key(
                    &mut self.workspace.timeline_clip_ops,
                    &project,
                    nav_key,
                    state.snapshot.playhead_tick,
                );
                if let ContextMenuKeyOutcome::Activated(_) = outcome {
                    self.workspace.timeline_clip_ops.context_menu.open = false;
                }
                return DirtyFlags::PAINT | DirtyFlags::LAYOUT;
            }
            return DirtyFlags::NONE;
        }

        if self.workspace.track_header_pro.color_popover.is_some()
            || self.workspace.track_header_pro.instrument_popover.is_some()
        {
            let nav = match key {
                AppKey::Up => Some(PopoverNavKey::ArrowUp),
                AppKey::Down => Some(PopoverNavKey::ArrowDown),
                AppKey::Left => Some(PopoverNavKey::ArrowLeft),
                AppKey::Right => Some(PopoverNavKey::ArrowRight),
                AppKey::Enter => Some(PopoverNavKey::Confirm),
                AppKey::Escape => Some(PopoverNavKey::Escape),
                _ => None,
            };
            if let Some(nav_key) = nav {
                let act = if self.workspace.track_header_pro.color_popover.is_some() {
                    TrackHeaderProAction::PaletteKeyNav(nav_key)
                } else {
                    TrackHeaderProAction::InstrumentKeyNav(nav_key)
                };
                return self.apply_track_header_pro_action(state, act);
            }
            return DirtyFlags::NONE;
        }

        match key {
            AppKey::Undo => return self.apply_action(state, DawAction::Undo),
            AppKey::Redo => return self.apply_action(state, DawAction::Redo),
            _ => {}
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

        if shortcut_mods == ShortcutModifiers::NONE
            && shortcut_key == ShortcutKey::KeyS
            && self.workspace.active_pane == ActiveWorkspacePane::Timeline
        {
            return self.execute_shortcut_command(state, ShortcutCommand::SplitAtPlayhead);
        }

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
            ShortcutCommand::ToggleWorkspaceViewMode => self.toggle_workspace_view_mode(state),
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
            ShortcutCommand::SplitAtPlayhead => {
                if let (Some(track_id), Some(clip_id)) = (
                    self.workspace.timeline.selected_track_id,
                    self.workspace.timeline.selected_clip_id,
                ) {
                    return self.apply_workspace_action(
                        state,
                        WorkspaceAction::SplitMidiClip {
                            track_id,
                            clip_id,
                            split_tick: state.snapshot.playhead_tick,
                        },
                    );
                }
                DirtyFlags::NONE
            }
            ShortcutCommand::DuplicateClip => {
                if let (Some(track_id), Some(clip_id)) = (
                    self.workspace.timeline.selected_track_id,
                    self.workspace.timeline.selected_clip_id,
                ) {
                    let project = self.bridge.active_project();
                    if let Some(clip) = project
                        .tracks
                        .get(&track_id)
                        .and_then(|t| t.clips.get(&clip_id))
                    {
                        let target_start = clip.start.get().saturating_add(clip.duration.get());
                        return self.apply_workspace_action(
                            state,
                            WorkspaceAction::DuplicateMidiClip {
                                track_id,
                                source_clip_id: clip_id,
                                target_start_tick: target_start,
                            },
                        );
                    }
                }
                DirtyFlags::NONE
            }
            ShortcutCommand::OpenCommandPalette => {
                self.apply_command_palette_action(state, CommandPaletteAction::OpenPalette)
            }
            ShortcutCommand::OpenShortcutCheatsheet => {
                self.apply_command_palette_action(state, CommandPaletteAction::OpenCheatsheet)
            }
            ShortcutCommand::ZoomReset => {
                self.workspace.timeline.pixels_per_tick = DEFAULT_PIXELS_PER_TICK;
                self.workspace.timeline_nav.viewport.pixels_per_tick = DEFAULT_PIXELS_PER_TICK;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ShortcutCommand::RenameSelection => {
                let outcome = self.apply_native_focus_event(
                    crate::views::shortcuts::NativeFocusEvent::Focus {
                        widget_key: KEY_CLIP_RENAME_INPUT,
                    },
                );
                if outcome.changed {
                    DirtyFlags::PAINT
                } else {
                    DirtyFlags::NONE
                }
            }
            ShortcutCommand::Undo => self.apply_action(state, DawAction::Undo),
            ShortcutCommand::Redo => self.apply_action(state, DawAction::Redo),
            ShortcutCommand::ZoomInTimeline => {
                self.workspace.timeline.pixels_per_tick = (self.workspace.timeline.pixels_per_tick
                    * 1.25)
                    .clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
                let _ = self.apply_timeline_nav_action(state, TimelineNavAction::ZoomInStep);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ShortcutCommand::ZoomOutTimeline => {
                self.workspace.timeline.pixels_per_tick = (self.workspace.timeline.pixels_per_tick
                    / 1.25)
                    .clamp(MIN_PIXELS_PER_TICK, MAX_PIXELS_PER_TICK);
                let _ = self.apply_timeline_nav_action(state, TimelineNavAction::ZoomOutStep);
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
                self.workspace.timeline_clip_ops.context_menu.open = false;
                self.workspace.track_header_pro.color_popover = None;
                self.workspace.track_header_pro.instrument_popover = None;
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
