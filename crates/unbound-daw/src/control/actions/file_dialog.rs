use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge, UiEngineCommand};
use crate::control::actions::{mutating_cmd, req_str, resolve_target_track};
use crate::views::WorkspaceViewState;
use crate::views::file_dialog::{
    FileDialogKind, FileDialogOutcome, FileDialogPort, FileDialogRequest, HeadlessFileDialogStub,
};
use crate::views::layout::ToastNotice;
use crate::views::project_ux::{
    ProjectBundleUiSummary, build_bundle_loaded_toast, build_bundle_saved_toast,
};

pub(crate) fn file_dialog_control_commands() -> Vec<ControlCommandSpec> {
    vec![mutating_cmd(
        "daw.file_dialog.run",
        "通过统一文件对话框适配层执行打开/保存/导入/导出动作",
        json!({ "type": "object", "required": ["kind"], "properties": { "kind": { "type": "string" }, "path": { "type": "string" }, "track_id": { "type": "integer" }, "start_tick": { "type": "integer" } } }),
    )]
}

fn parse_dialog_kind(raw: &str) -> Result<FileDialogKind, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "open_project" => Ok(FileDialogKind::OpenProject),
        "save_project" => Ok(FileDialogKind::SaveProject),
        "import_midi" => Ok(FileDialogKind::ImportMidi),
        "export_midi" => Ok(FileDialogKind::ExportMidi),
        "import_audio" => Ok(FileDialogKind::ImportAudio),
        "export_wav" => Ok(FileDialogKind::ExportWav),
        other => Err(BridgeError::InvalidParam(format!(
            "未知文件对话框类型：{other}"
        ))),
    }
}

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    if name != "daw.file_dialog.run" {
        return Ok(None);
    }

    let kind = parse_dialog_kind(req_str(params, "kind")?)?;
    let mut stub = HeadlessFileDialogStub::new();
    if let Some(raw_path) = params.get("path").and_then(Value::as_str) {
        stub.push_selected(PathBuf::from(raw_path));
    }
    let request =
        FileDialogRequest::for_kind(kind).with_initial_dir(default_export_dir.to_path_buf());
    let outcome = stub.pick_file(&request);
    let snapshot = match outcome {
        FileDialogOutcome::Selected(selected) => match kind {
            FileDialogKind::ExportWav => {
                let output_dir = selected
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(default_export_dir)
                    .to_path_buf();
                let file_name = selected
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unbound-daw-mixdown.wav")
                    .to_string();
                bridge.dispatch(UiEngineCommand::ExportWav {
                    output_dir,
                    file_name,
                })?
            }
            FileDialogKind::ExportMidi => {
                let output_dir = selected
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(default_export_dir);
                let file_name = selected
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unbound-daw-export.mid");
                let _ = bridge.export_smf(output_dir, file_name)?;
                bridge.snapshot()
            }
            FileDialogKind::ImportMidi => {
                let _ = bridge.import_smf(&selected)?;
                bridge.snapshot()
            }
            FileDialogKind::ImportAudio => {
                let track_id = resolve_target_track(bridge, workspace, params)?;
                let start_tick = params
                    .get("start_tick")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let _ = bridge.import_audio_clip_wav(track_id, &selected, start_tick)?;
                workspace.waveform_peaks = bridge.waveform_peaks();
                bridge.snapshot()
            }
            FileDialogKind::OpenProject => {
                let loaded = bridge.load_project_bundle(&selected)?;
                let project_name = loaded.outcome.project.name.as_str().to_string();
                let file_name = selected
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("project.udaw");
                workspace.project_bundle =
                    ProjectBundleUiSummary::from_loaded_bundle(project_name, &loaded);
                workspace.layout.toast_notice = Some(build_bundle_loaded_toast(file_name, &loaded));
                workspace.waveform_peaks = bridge.waveform_peaks();
                bridge.snapshot()
            }
            FileDialogKind::SaveProject => {
                let (saved_path, manifest) = bridge.save_project_bundle(&selected)?;
                let project_name = bridge.active_project().name.as_str().to_string();
                let file_name = saved_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("project.udaw");
                workspace.project_bundle =
                    ProjectBundleUiSummary::from_saved_manifest(project_name, &manifest);
                workspace.layout.toast_notice =
                    Some(build_bundle_saved_toast(file_name, &manifest));
                bridge.snapshot()
            }
        },
        FileDialogOutcome::Cancelled => {
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已取消文件选择".to_string(),
                detail: None,
                is_error: false,
            });
            bridge.snapshot()
        }
        FileDialogOutcome::Unavailable(reason) => {
            workspace.layout.toast_notice = Some(ToastNotice {
                message: reason,
                detail: None,
                is_error: true,
            });
            bridge.snapshot()
        }
    };
    Ok(Some(snapshot))
}
