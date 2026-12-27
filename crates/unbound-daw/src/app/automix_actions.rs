use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::preview::PreviewSlot;

use crate::app::{DawApp, DawAppState};
use crate::bridge::DEFAULT_AUTOMIX_ITERATIONS;
use crate::views::layout::ToastNotice;

impl DawApp {
    pub(crate) fn handle_start_automix(&mut self, state: &mut DawAppState) -> DirtyFlags {
        match self
            .bridge
            .automix_start(None, DEFAULT_AUTOMIX_ITERATIONS, true)
        {
            Ok(snap) => {
                state.snapshot = self.bridge.snapshot();
                self.workspace.layout.select_automix_tab();
                self.workspace.automix = Some(snap);
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "智能混音分析与寻优已完成".to_string(),
                    detail: Some("可切换 A/B 对比试听并一键应用最优方案".to_string()),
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

    pub(crate) fn handle_preview_automix(
        &mut self,
        state: &mut DawAppState,
        slot: PreviewSlot,
        candidate_index: Option<usize>,
    ) -> DirtyFlags {
        match self.bridge.automix_preview(slot, candidate_index) {
            Ok(snap) => {
                state.snapshot = self.bridge.snapshot();
                self.workspace.automix = Some(snap);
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

    pub(crate) fn handle_apply_automix(
        &mut self,
        state: &mut DawAppState,
        candidate_index: Option<usize>,
    ) -> DirtyFlags {
        match self.bridge.automix_apply(candidate_index) {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "已应用智能混音方案".to_string(),
                    detail: Some("支持随时点击一键回滚恢复混音前状态".to_string()),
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

    pub(crate) fn handle_rollback_automix(&mut self, state: &mut DawAppState) -> DirtyFlags {
        match self.bridge.automix_rollback() {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "已回滚智能混音变更".to_string(),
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
