use unbound_app::prelude::DirtyFlags;

use crate::app::{DawApp, DawAppState};
use crate::views::layout::ToastNotice;
use crate::views::mastering_rack::MasteringRackAction;
use crate::views::sampler_matrix::SamplerMatrixAction;

impl DawApp {
    pub fn apply_sampler_matrix_action(
        &mut self,
        state: &mut DawAppState,
        action: SamplerMatrixAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match self
            .bridge
            .execute_sampler_matrix_action(&mut self.workspace.sampler_matrix, action)
        {
            Ok(_) => {
                state.snapshot = self.bridge.snapshot();
                self.sync_workspace_from_bridge();
                let status = self.workspace.sampler_matrix.status_notice.clone();
                if !status.is_empty() {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: status,
                        detail: None,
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

    pub fn apply_mastering_rack_action(
        &mut self,
        state: &mut DawAppState,
        action: MasteringRackAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match self
            .bridge
            .execute_mastering_rack_action(&mut self.workspace.mastering_rack, action)
        {
            Ok(_) => {
                state.snapshot = self.bridge.snapshot();
                self.sync_workspace_from_bridge();
                let status = self.workspace.mastering_rack.status_message.clone();
                if !status.is_empty() {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: status,
                        detail: None,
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

    pub fn apply_m3_preset_load(&mut self, state: &mut DawAppState, preset_id: &str) -> DirtyFlags {
        state.notice_message = None;
        match self.bridge.load_m3_preset(
            preset_id,
            &mut self.workspace.mastering_rack,
            &mut self.workspace.sampler_matrix,
        ) {
            Ok(msg) => {
                self.workspace.preset_browser.selected_preset_id = Some(preset_id.to_string());
                self.workspace.preset_browser.status_message = msg.clone();
                state.snapshot = self.bridge.snapshot();
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: msg,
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
