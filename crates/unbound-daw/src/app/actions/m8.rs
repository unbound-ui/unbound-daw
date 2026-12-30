use serde_json::json;
use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::project_archive::ArchiveOptions;

use crate::app::{DawApp, DawAppState};
use crate::bridge::audio_backend::hardware_prefs::{
    CTL_HARDWARE_PREFS_REFRESH, CTL_HARDWARE_PREFS_RESET, CTL_HARDWARE_PREFS_SAVE,
    CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES, CTL_HARDWARE_PREFS_SET_INPUT,
    CTL_HARDWARE_PREFS_SET_MIDI_PORT, CTL_HARDWARE_PREFS_SET_OUTPUT,
    CTL_HARDWARE_PREFS_SET_SAMPLE_RATE, CTL_HARDWARE_PREFS_TRIGGER_TONE,
};
use crate::bridge::streaming_delivery::{
    execute_streaming_delivery_export_from_bridge, sync_streaming_delivery_stems_from_bridge,
};
use crate::views::collab_proposal_review::{
    AuditionSlot, ProposalReviewAction, ProposalReviewEvent,
};
use crate::views::hardware_prefs::{HardwarePrefsViewAction, HardwarePrefsViewEvent};
use crate::views::layout::ToastNotice;
use crate::views::project_archive::{
    ArchiveDialogTab, ProjectArchiveAction, apply_project_archive_action,
};
use crate::views::streaming_delivery::{StreamingDeliveryAction, StreamingDeliveryEvent};

impl DawApp {
    pub(crate) fn open_hardware_prefs_modal(&mut self) -> DirtyFlags {
        if let Some(snap) = self.bridge.hardware_prefs_snapshot() {
            self.workspace.hardware_prefs.sync_snapshot(snap);
        }
        self.workspace.layout.open_hardware_prefs();
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn open_project_archive_modal(&mut self, tab: ArchiveDialogTab) -> DirtyFlags {
        if let Ok(meta) = self.bridge.project_archive_metadata() {
            self.workspace.project_archive.sync_from_metadata(&meta);
        }
        self.workspace.project_archive.active_tab = tab;
        self.workspace.layout.open_project_archive();
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn open_streaming_delivery_modal(&mut self) -> DirtyFlags {
        sync_streaming_delivery_stems_from_bridge(
            self.bridge.as_mut(),
            &mut self.workspace.streaming_delivery,
        );
        self.workspace.layout.open_streaming_delivery();
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn open_collab_proposal_review_modal(&mut self) -> DirtyFlags {
        self.workspace.collab_proposal_review.playhead_tick = self.bridge.snapshot().playhead_tick;
        self.workspace.layout.open_collab_proposal_review();
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn apply_hardware_prefs_action(
        &mut self,
        state: &mut DawAppState,
        action: HardwarePrefsViewAction,
    ) -> DirtyFlags {
        let changed = self.workspace.hardware_prefs.apply_action(action);
        let events = self.workspace.hardware_prefs.drain_events();
        let mut updated = changed;
        for event in events {
            let result = match event {
                HardwarePrefsViewEvent::RefreshDevicesRequested => self
                    .bridge
                    .execute_hardware_prefs_ctl(CTL_HARDWARE_PREFS_REFRESH, &json!({})),
                HardwarePrefsViewEvent::OutputDeviceSelected(device_id) => {
                    self.bridge.execute_hardware_prefs_ctl(
                        CTL_HARDWARE_PREFS_SET_OUTPUT,
                        &json!({ "device_id": device_id }),
                    )
                }
                HardwarePrefsViewEvent::InputDeviceSelected(device_id) => {
                    self.bridge.execute_hardware_prefs_ctl(
                        CTL_HARDWARE_PREFS_SET_INPUT,
                        &json!({ "device_id": device_id }),
                    )
                }
                HardwarePrefsViewEvent::SampleRateSelected(sample_rate_hz) => {
                    self.bridge.execute_hardware_prefs_ctl(
                        CTL_HARDWARE_PREFS_SET_SAMPLE_RATE,
                        &json!({ "sample_rate_hz": sample_rate_hz }),
                    )
                }
                HardwarePrefsViewEvent::BufferFramesSelected(buffer_frames) => {
                    self.bridge.execute_hardware_prefs_ctl(
                        CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES,
                        &json!({ "buffer_frames": buffer_frames }),
                    )
                }
                HardwarePrefsViewEvent::MidiPortToggled { port_id, enabled } => {
                    self.bridge.execute_hardware_prefs_ctl(
                        CTL_HARDWARE_PREFS_SET_MIDI_PORT,
                        &json!({ "port_id": port_id, "enabled": enabled }),
                    )
                }
                HardwarePrefsViewEvent::CalibrationToneTriggered => self
                    .bridge
                    .execute_hardware_prefs_ctl(CTL_HARDWARE_PREFS_TRIGGER_TONE, &json!({})),
                HardwarePrefsViewEvent::SaveRequested => self
                    .bridge
                    .execute_hardware_prefs_ctl(CTL_HARDWARE_PREFS_SAVE, &json!({})),
                HardwarePrefsViewEvent::ResetRequested => self
                    .bridge
                    .execute_hardware_prefs_ctl(CTL_HARDWARE_PREFS_RESET, &json!({})),
            };
            match result {
                Ok(_) => {
                    if let Some(snap) = self.bridge.hardware_prefs_snapshot() {
                        self.workspace.hardware_prefs.sync_snapshot(snap);
                    }
                    state.snapshot = self.bridge.snapshot();
                    updated = true;
                }
                Err(err) => {
                    let msg = err.to_string();
                    self.workspace.hardware_prefs.status_message = msg.clone();
                    state.notice_message = Some(msg);
                    updated = true;
                }
            }
        }
        if updated {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub(crate) fn apply_project_archive_action(
        &mut self,
        state: &mut DawAppState,
        action: ProjectArchiveAction,
    ) -> DirtyFlags {
        let mut dirty = apply_project_archive_action(&mut self.workspace.project_archive, &action);
        if self.workspace.project_archive.metadata_save_requested {
            self.workspace.project_archive.metadata_save_requested = false;
            let meta = self.workspace.project_archive.to_core_metadata();
            match self.bridge.update_project_archive_metadata(&meta) {
                Ok(saved) => {
                    self.workspace.project_archive.sync_from_metadata(&saved);
                    self.workspace.project_archive.status_message =
                        "工程归档信息已保存".to_string();
                    state.snapshot = self.bridge.snapshot();
                    self.sync_workspace_from_bridge();
                    dirty = true;
                }
                Err(err) => {
                    let msg = err.to_string();
                    self.workspace.project_archive.status_message = msg.clone();
                    state.notice_message = Some(msg);
                    dirty = true;
                }
            }
        }
        if self.workspace.project_archive.archive_save_requested {
            self.workspace.project_archive.archive_save_requested = false;
            let target = state.export_dir.join("project_archive.ubdaw");
            let opts = ArchiveOptions {
                write_legacy_v1_manifest: self
                    .workspace
                    .project_archive
                    .confirm
                    .write_legacy_compat,
                ..ArchiveOptions::default()
            };
            match self.bridge.collect_all_and_save_archive(&target, &opts) {
                Ok(saved) => {
                    self.workspace
                        .project_archive
                        .sync_from_summary(&saved.summary);
                    self.workspace.project_archive.status_message =
                        format!("已完成归档保存：{}", saved.path.display());
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: "工程归档打包完成".to_string(),
                        detail: Some(saved.path.display().to_string()),
                        is_error: false,
                    });
                    dirty = true;
                }
                Err(err) => {
                    self.workspace.project_archive.confirm.is_saving = false;
                    let msg = err.to_string();
                    self.workspace.project_archive.status_message = msg.clone();
                    state.notice_message = Some(msg);
                    dirty = true;
                }
            }
        }
        if dirty {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub(crate) fn apply_streaming_delivery_action(
        &mut self,
        state: &mut DawAppState,
        action: StreamingDeliveryAction,
    ) -> DirtyFlags {
        let changed = match self.workspace.streaming_delivery.apply_action(action) {
            Ok(c) => c,
            Err(err) => {
                state.notice_message = Some(format!("流媒体导出配置无效：{err:?}"));
                return DirtyFlags::PAINT;
            }
        };
        let events = self.workspace.streaming_delivery.drain_events();
        let mut updated = changed;
        for event in events {
            match event {
                StreamingDeliveryEvent::ExportRequested(request) => {
                    match execute_streaming_delivery_export_from_bridge(
                        self.bridge.as_mut(),
                        &state.export_dir,
                        &mut self.workspace.streaming_delivery,
                        &request,
                    ) {
                        Ok(report) => {
                            self.workspace.layout.toast_notice = Some(ToastNotice {
                                message: format!(
                                    "成品交付导出完成（共 {} 个文件）",
                                    report.certificate.files.len()
                                ),
                                detail: Some(state.export_dir.display().to_string()),
                                is_error: false,
                            });
                            state.snapshot = self.bridge.snapshot();
                            self.sync_workspace_from_bridge();
                            updated = true;
                        }
                        Err(err) => {
                            let msg = err.to_string();
                            state.notice_message = Some(msg);
                            updated = true;
                        }
                    }
                }
                StreamingDeliveryEvent::ExportCancelled => {
                    updated = true;
                }
            }
        }
        if updated {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }

    pub(crate) fn apply_collab_proposal_review_action(
        &mut self,
        state: &mut DawAppState,
        action: ProposalReviewAction,
    ) -> DirtyFlags {
        let changed = match self.workspace.collab_proposal_review.apply_action(action) {
            Ok(c) => c,
            Err(err) => {
                state.notice_message = Some(format!("方案审阅操作无效：{err:?}"));
                return DirtyFlags::PAINT;
            }
        };
        let events = self.workspace.collab_proposal_review.drain_events();
        let mut updated = changed;
        for event in events {
            match event {
                ProposalReviewEvent::AuditionSlotSwitched { slot, .. } => {
                    let preview_slot = match slot {
                        AuditionSlot::Baseline => PreviewSlot::BaselineA,
                        AuditionSlot::ProposalA
                        | AuditionSlot::ProposalB
                        | AuditionSlot::ProposalC => PreviewSlot::CandidateB,
                    };
                    let _ = self.bridge.collab_switch_preview_slot(preview_slot);
                    updated = true;
                }
                ProposalReviewEvent::AcceptAllRequested { proposal_id, .. }
                | ProposalReviewEvent::AcceptPartialRequested { proposal_id, .. } => {
                    let _ = self.bridge.collab_commit_preview();
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: format!("已采纳协作方案 {proposal_id}"),
                        detail: None,
                        is_error: false,
                    });
                    state.snapshot = self.bridge.snapshot();
                    self.sync_workspace_from_bridge();
                    updated = true;
                }
                ProposalReviewEvent::RollbackAllRequested { .. } => {
                    let _ = self.handle_rollback_last_collab(state);
                    updated = true;
                }
            }
        }
        if updated {
            DirtyFlags::PAINT | DirtyFlags::LAYOUT
        } else {
            DirtyFlags::NONE
        }
    }
}
