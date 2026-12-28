use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::autosave::RecoveryAction;

use crate::app::{DawApp, DawAppState};
use crate::bridge::{DEFAULT_SOUND_MATCH_ITERATIONS, UiEngineCommand};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::views::layout::ToastNotice;

impl DawApp {
    pub(super) fn handle_import_reference_audio(&mut self, state: &mut DawAppState) -> DirtyFlags {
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

    pub(super) fn handle_start_audio_to_patch(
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

    pub(super) fn handle_preview_audio_to_patch(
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

    pub(super) fn handle_apply_audio_to_patch(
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

    pub(super) fn handle_rollback_audio_to_patch(&mut self, state: &mut DawAppState) -> DirtyFlags {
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

    pub(super) fn handle_recovery_action(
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
