use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::bus::Command;
use unbound_daw_core::model::{GainDb, Project};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, Timebase};

use crate::app::{DawApp, DawAppState};
use crate::bridge::BridgeError;
use crate::views::layout::ToastNotice;

impl DawApp {
    pub(crate) fn handle_open_collab_diff(&mut self, state: &mut DawAppState) -> DirtyFlags {
        self.diff_ghost_hidden = false;
        let status = self.bridge.collab_status();
        if status.preview_active {
            self.sync_workspace_from_bridge();
            self.workspace.layout.toast_notice = Some(ToastNotice {
                message: "变更对比".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
        } else {
            let project = self.bridge.active_project();
            let commands = build_collab_preview_commands(&project);
            if !commands.is_empty() {
                match self
                    .bridge
                    .collab_begin_preview("智能协同编曲建议", commands)
                {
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
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_toggle_collab_ab_preview(
        &mut self,
        state: &mut DawAppState,
    ) -> DirtyFlags {
        self.diff_ghost_hidden = false;
        let current = self.bridge.collab_status();
        let res = if !current.preview_active {
            let project = self.bridge.active_project();
            let commands = build_collab_preview_commands(&project);
            if commands.is_empty() {
                Err(BridgeError::InvalidParam("无法构建候选变更".to_string()))
            } else {
                self.bridge
                    .collab_begin_preview("智能协同 A/B 试听", commands)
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
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_rollback_last_collab(&mut self, state: &mut DawAppState) -> DirtyFlags {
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
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}

pub(crate) fn build_collab_preview_commands(project: &Project) -> Vec<Command> {
    let mut commands = Vec::new();
    let next_bpm_milli =
        (project.timebase.bpm_milli().get() + 4_000).clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
    if let Ok(bpm) = BpmMilli::new(next_bpm_milli) {
        let next_tb = Timebase::new(bpm, project.timebase.time_signature());
        commands.push(Command::SetTimebase { timebase: next_tb });
    }
    if let Some((&track_id, track)) = project.tracks.iter().next() {
        let next_gain = (track.gain_db.get() - 1.5).clamp(-60.0, 6.0);
        if let Ok(gain_db) = GainDb::new(next_gain) {
            commands.push(Command::SetTrackParams {
                track_id,
                name: None,
                mute: None,
                solo: None,
                gain_db: Some(gain_db),
                pan: None,
            });
        }
    }
    commands
}
