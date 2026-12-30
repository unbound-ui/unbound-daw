mod content_browser;
mod freeze;
mod m2;
mod m3;
mod m4;
pub mod m5;
mod m8;
mod modular;
mod sound_match;
mod spatial_reverb;
mod workspace;

use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::bus::Actor;

use crate::app::{DawApp, DawAppState};
use crate::bridge::{ExportState, UiEngineCommand, format_export_toast_detail};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::views::DawAction;
use crate::views::layout::ToastNotice;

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
                let target_id = if index == 1 {
                    crate::views::studio_theme::preset::StudioThemeId::DaylightHighContrast
                } else {
                    crate::views::studio_theme::preset::StudioThemeId::MidnightStudio
                };
                return self.apply_studio_theme_action(
                    state,
                    crate::views::studio_theme::StudioThemeAction::SelectTheme(target_id),
                    None,
                );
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
}
