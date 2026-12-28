use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::id::TrackId;

use crate::app::{DawApp, DawAppState};
use crate::bridge::UiEngineCommand;
use crate::views::freeze_panel::{
    BounceInPlaceDialogProps, FreezePanelAction, format_bounce_done_toast,
};
use crate::views::layout::ToastNotice;

impl DawApp {
    pub fn apply_freeze_panel_action(
        &mut self,
        state: &mut DawAppState,
        action: FreezePanelAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match action {
            FreezePanelAction::FreezeTrack { track_id } => {
                match self.bridge.freeze_track(track_id) {
                    Ok(snap) => {
                        self.workspace
                            .freeze_ui
                            .last_freeze_snapshots
                            .insert(track_id, snap.clone());
                        if self.workspace.freeze_ui.write_guard_track_id == Some(track_id) {
                            self.workspace.freeze_ui.write_guard_track_id = None;
                        }
                        state.snapshot = self.bridge.snapshot();
                        self.workspace.project_bundle.mark_dirty();
                        self.sync_workspace_from_bridge();
                        if !self.workspace.freeze_ui.stem_reports.is_empty()
                            || self.workspace.layout.stem_telemetry_drawer_active
                        {
                            let reports = self.bridge.analyze_track_stems_recommended();
                            self.workspace.freeze_ui.set_stem_reports(reports);
                        }
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: "音轨已冻结为只读音频缓存".to_string(),
                            detail: Some(format!(
                                "预计节省 {}% 算力",
                                snap.estimated_cpu_saving_pct
                            )),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        state.notice_message = Some(err.clone());
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: err,
                            detail: None,
                            is_error: true,
                        });
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::UnfreezeTrack { track_id } => {
                match self.bridge.unfreeze_track(track_id) {
                    Ok(()) => {
                        self.workspace
                            .freeze_ui
                            .last_freeze_snapshots
                            .remove(&track_id);
                        if self.workspace.freeze_ui.write_guard_track_id == Some(track_id) {
                            self.workspace.freeze_ui.write_guard_track_id = None;
                        }
                        state.snapshot = self.bridge.snapshot();
                        self.workspace.project_bundle.mark_dirty();
                        self.sync_workspace_from_bridge();
                        if !self.workspace.freeze_ui.stem_reports.is_empty()
                            || self.workspace.layout.stem_telemetry_drawer_active
                        {
                            let reports = self.bridge.analyze_track_stems_recommended();
                            self.workspace.freeze_ui.set_stem_reports(reports);
                        }
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: "已解冻音轨并恢复可编辑状态".to_string(),
                            detail: None,
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        state.notice_message = Some(err.clone());
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: err,
                            detail: None,
                            is_error: true,
                        });
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::OpenBounceDialog { track_id } => {
                let project = self.bridge.active_project();
                let track_name = project
                    .tracks
                    .get(&track_id)
                    .map(|t| t.name.as_str().to_string())
                    .unwrap_or_else(|| format!("音轨 {}", track_id.get()));
                let mut dialog = BounceInPlaceDialogProps::new(track_id, track_name, state.theme);
                dialog.loop_range_ticks = project
                    .loop_region
                    .map(|r| (r.start().get(), r.end().get()));
                self.workspace.freeze_ui.bounce_dialog = Some(dialog);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::SetBounceReplaceInPlace(_)
            | FreezePanelAction::AdjustBounceTailSeconds(_)
            | FreezePanelAction::SetBounceUseLoopRange(_)
            | FreezePanelAction::SetBounceNormalize(_) => {
                if let Some(dialog) = self.workspace.freeze_ui.bounce_dialog.as_mut() {
                    dialog.apply_action(&action);
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::ConfirmBounceInPlace => {
                let Some(dialog) = self.workspace.freeze_ui.bounce_dialog.clone() else {
                    return DirtyFlags::NONE;
                };
                let req = dialog.to_bridge_request();
                match self.bridge.bounce_track_in_place(req) {
                    Ok(target_track_id) => {
                        self.workspace.freeze_ui.bounce_dialog = None;
                        self.workspace.timeline.selected_track_id = Some(target_track_id);
                        state.snapshot = self.bridge.snapshot();
                        self.workspace.project_bundle.mark_dirty();
                        self.sync_workspace_from_bridge();
                        if !self.workspace.freeze_ui.stem_reports.is_empty()
                            || self.workspace.layout.stem_telemetry_drawer_active
                        {
                            let reports = self.bridge.analyze_track_stems_recommended();
                            self.workspace.freeze_ui.set_stem_reports(reports);
                        }
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: format_bounce_done_toast(dialog.replace_in_place).to_string(),
                            detail: None,
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        state.notice_message = Some(err.clone());
                        if err.contains("已冻结") {
                            self.workspace.freeze_ui.write_guard_track_id = Some(dialog.track_id);
                        }
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: err,
                            detail: None,
                            is_error: true,
                        });
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::CancelBounceInPlace => {
                self.workspace.freeze_ui.bounce_dialog = None;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::DismissWriteGuard => {
                self.workspace.freeze_ui.write_guard_track_id = None;
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::RefreshStemTelemetry => {
                let reports = self.bridge.analyze_track_stems_recommended();
                let count = reports.len();
                self.workspace.freeze_ui.set_stem_reports(reports);
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("已更新 {count} 条音轨的分轨响度与冻结推荐"),
                    detail: None,
                    is_error: false,
                });
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            FreezePanelAction::SelectStemTrack { track_id } => {
                self.select_track_by_id(state, track_id);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
        }
    }

    fn select_track_by_id(&mut self, state: &mut DawAppState, track_id: TrackId) {
        self.workspace.timeline.selected_track_id = Some(track_id);
        let project = self.bridge.active_project();
        if let Some(track) = project.tracks.get(&track_id) {
            self.workspace.timeline.selected_clip_id = track.clips.keys().next().copied();
        }
        if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
            let _ = self.dispatch_bridge(state, UiEngineCommand::SelectTrack(idx));
        }
    }
}
