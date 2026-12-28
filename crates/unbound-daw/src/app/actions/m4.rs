use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::id::TrackId;

use crate::app::{DawApp, DawAppState};
use crate::views::freeze_panel::FreezePanelAction;
use crate::views::layout::ToastNotice;
use crate::views::perf_export_hud::{PerfExportHudAction, PerfExportHudEvent};

impl DawApp {
    pub fn apply_perf_export_hud_action(
        &mut self,
        state: &mut DawAppState,
        action: PerfExportHudAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match action {
            PerfExportHudAction::ResetXrunCounter => {
                self.bridge
                    .m4_reset_xrun_counter(&mut self.workspace.perf_export_hud);
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "过载计数已重置".to_string(),
                    detail: None,
                    is_error: false,
                });
            }
            PerfExportHudAction::StartExport => {
                match self.workspace.perf_export_hud.validate_export_config() {
                    Ok(request) => {
                        match self.bridge.m4_execute_delivery_export(
                            &state.export_dir,
                            &mut self.workspace.perf_export_hud,
                            &request,
                        ) {
                            Ok(report) => {
                                self.workspace.layout.toast_notice = Some(ToastNotice {
                                    message: format!("导出完成，共 {} 个文件", report.files.len()),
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
                    }
                    Err(err) => {
                        let msg = format!("{err:?}");
                        state.notice_message = Some(msg.clone());
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: msg,
                            detail: None,
                            is_error: true,
                        });
                    }
                }
            }
            PerfExportHudAction::TriggerFreezeHotspotSuggestion => {
                match self
                    .workspace
                    .perf_export_hud
                    .apply_action(PerfExportHudAction::TriggerFreezeHotspotSuggestion)
                {
                    Ok(_) => {
                        let events = self.workspace.perf_export_hud.drain_events();
                        for event in events {
                            if let PerfExportHudEvent::SuggestFreezeHotspotTrack {
                                track_id, ..
                            } = event
                            {
                                let _ = self.apply_freeze_panel_action(
                                    state,
                                    FreezePanelAction::FreezeTrack {
                                        track_id: TrackId::new(track_id),
                                    },
                                );
                            }
                        }
                        self.bridge
                            .m4_sample_telemetry(&mut self.workspace.perf_export_hud);
                    }
                    Err(err) => {
                        let msg = format!("{err:?}");
                        state.notice_message = Some(msg.clone());
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: msg,
                            detail: None,
                            is_error: true,
                        });
                    }
                }
            }
            PerfExportHudAction::CancelExport => {
                let _ = self
                    .workspace
                    .perf_export_hud
                    .apply_action(PerfExportHudAction::CancelExport);
                let _ = self.workspace.perf_export_hud.drain_events();
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: "已取消当前导出任务".to_string(),
                    detail: None,
                    is_error: false,
                });
            }
            PerfExportHudAction::RequestManualBackup => {
                match self
                    .bridge
                    .m4_create_snapshot(&mut self.workspace.perf_export_hud)
                {
                    Ok(seq) => {
                        self.workspace.layout.toast_notice = Some(ToastNotice {
                            message: format!("已保存增量快照（第 {seq} 版）"),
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
            }
            PerfExportHudAction::RecoverLatestSnapshot => {
                match self
                    .bridge
                    .m4_recover_snapshot(&mut self.workspace.perf_export_hud)
                {
                    Ok(msg) => {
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
            }
            PerfExportHudAction::LoadPresetRow(preset_id) => {
                return self.apply_m3_preset_load(state, &preset_id);
            }
            other => {
                if let Err(err) = self.workspace.perf_export_hud.apply_action(other) {
                    let msg = format!("{err:?}");
                    state.notice_message = Some(msg.clone());
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: msg,
                        detail: None,
                        is_error: true,
                    });
                }
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}
