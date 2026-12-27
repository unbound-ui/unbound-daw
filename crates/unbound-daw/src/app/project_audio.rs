use std::path::Path;

use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::audio_record::AudioRecordState;

use crate::app::{DawApp, DawAppState};
use crate::views::file_dialog::FileDialogKind;
use crate::views::layout::ToastNotice;
use crate::views::project_ux::{
    MidiHotplugNotice, ProjectBundleUiSummary, build_audio_record_failed_toast,
    build_bundle_loaded_toast, build_bundle_saved_toast,
};
use crate::views::shortcuts::TextInputFieldKind;

impl DawApp {
    pub(crate) fn handle_request_open_project(&mut self, state: &mut DawAppState) -> DirtyFlags {
        self.run_file_dialog(state, FileDialogKind::OpenProject)
    }

    pub(crate) fn handle_request_save_project(&mut self, state: &mut DawAppState) -> DirtyFlags {
        self.run_file_dialog(state, FileDialogKind::SaveProject)
    }

    pub(crate) fn handle_save_project_bundle_path(
        &mut self,
        state: &mut DawAppState,
        path: &Path,
    ) -> DirtyFlags {
        match self.bridge.save_project_bundle(path) {
            Ok((saved_path, manifest)) => {
                let project_name = self.bridge.active_project().name.as_str().to_string();
                let file_name = saved_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("project.udaw");
                self.workspace.project_bundle =
                    ProjectBundleUiSummary::from_saved_manifest(project_name, &manifest);
                self.workspace.layout.toast_notice =
                    Some(build_bundle_saved_toast(file_name, &manifest));
                state.snapshot = self.bridge.snapshot();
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

    pub(crate) fn handle_open_project_bundle_path(
        &mut self,
        state: &mut DawAppState,
        path: &Path,
    ) -> DirtyFlags {
        match self.bridge.load_project_bundle(path) {
            Ok(loaded) => {
                let project_name = loaded.outcome.project.name.as_str().to_string();
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("project.udaw");
                self.workspace.project_bundle =
                    ProjectBundleUiSummary::from_loaded_bundle(project_name, &loaded);
                self.workspace.layout.toast_notice =
                    Some(build_bundle_loaded_toast(file_name, &loaded));
                state.snapshot = self.bridge.snapshot();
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

    pub(crate) fn handle_cycle_audio_input_device(&mut self) -> DirtyFlags {
        let (devices, selected) = self.bridge.cycle_audio_input_device();
        self.workspace.audio_input_devices = devices;
        self.workspace.selected_audio_input_id = selected;
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_set_text_input_focus(
        &mut self,
        widget_key: Option<u64>,
        kind: Option<TextInputFieldKind>,
    ) -> DirtyFlags {
        if self.workspace.text_input_focus.sync(widget_key, kind) {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub(crate) fn poll_runtime_devices(&mut self) -> bool {
        let mut changed = false;
        let events = self.bridge.poll_midi_hotplug_events();
        if let Some(last) = events.last() {
            let notice = MidiHotplugNotice::from_event(last);
            self.workspace.layout.toast_notice = Some(notice.to_toast_notice());
            self.workspace.last_midi_hotplug = Some(notice);
            self.workspace.midi_recording = Some(self.bridge.midi_recording_snapshot());
            changed = true;
        }
        let next_audio_state = self.bridge.audio_record_state();
        if next_audio_state != self.workspace.audio_record_state {
            if let Some(toast) = build_audio_record_failed_toast(&next_audio_state) {
                self.workspace.layout.toast_notice = Some(toast);
            }
            self.workspace.audio_record_state = next_audio_state;
            changed = true;
        }
        if matches!(
            self.workspace.audio_record_state,
            AudioRecordState::Recording { .. }
        ) {
            changed = true;
        }
        changed
    }
}
