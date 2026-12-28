use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{
    destructive_cmd, empty_schema, mutating_cmd, readonly_cmd, req_str, resolve_target_track,
};
use crate::views::WorkspaceViewState;
use crate::views::project_ux::{
    MidiHotplugNotice, ProjectBundleUiSummary, build_audio_record_failed_toast,
    build_bundle_loaded_toast, build_bundle_saved_toast,
};
use crate::views::shortcuts::TextInputFieldKind;

pub(crate) fn e6_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        readonly_cmd(
            "daw.focus.set",
            "设置或清除当前文本输入框焦点状态以驱动快捷键上下文",
            json!({ "type": "object", "properties": { "focused": { "type": "boolean" }, "widget_key": { "type": "integer" }, "kind": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.project.save_bundle",
            "将当前工程及音频素材原子打包保存为 .udaw 工程包",
            json!({ "type": "object", "properties": { "path": { "type": "string" }, "file_name": { "type": "string" } } }),
        ),
        destructive_cmd(
            "daw.project.load_bundle",
            "打开 .udaw 工程包并恢复工程与音频素材（缺损时降级提示）",
            json!({ "type": "object", "properties": { "path": { "type": "string" }, "file_name": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.audio_input.cycle",
            "轮换当前音频采集输入设备",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.audio_record.arm",
            "武装指定音轨准备音频录制",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "monitor_input": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.audio_record.start",
            "开始实时音频录制",
            json!({ "type": "object", "properties": { "start_tick": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_record.inject_sine",
            "向虚拟回环音频输入注入正弦波测试信号",
            json!({ "type": "object", "properties": { "freq_hz": { "type": "number" }, "frames": { "type": "integer" }, "amplitude": { "type": "number" } } }),
        ),
        mutating_cmd(
            "daw.audio_record.stop",
            "停止音频录制并将采样提交为音频片段",
            empty_schema(),
        ),
        destructive_cmd(
            "daw.audio_record.reset",
            "重置音频录制状态机回到空闲态",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.midi.hotplug.simulate",
            "模拟 MIDI 端口热插拔连接或断开事件",
            json!({ "type": "object", "required": ["action", "port_id"], "properties": { "action": { "type": "string", "enum": ["connect", "disconnect"] }, "port_id": { "type": "string" }, "name": { "type": "string" } } }),
        ),
    ]
}

fn parse_focus_kind(raw: &str) -> TextInputFieldKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "project_title" => TextInputFieldKind::ProjectTitle,
        "track_rename" => TextInputFieldKind::TrackRename,
        "automation_value_input" => TextInputFieldKind::AutomationValueInput,
        "param_numeric_input" => TextInputFieldKind::ParamNumericInput,
        _ => TextInputFieldKind::SearchFilter,
    }
}

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    let snapshot = match name {
        "daw.focus.set" => {
            let focused = params
                .get("focused")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if focused {
                let key = params
                    .get("widget_key")
                    .and_then(Value::as_u64)
                    .unwrap_or(1);
                let kind = params
                    .get("kind")
                    .and_then(Value::as_str)
                    .map(parse_focus_kind)
                    .unwrap_or(TextInputFieldKind::TrackRename);
                workspace.text_input_focus.focus(key, kind);
            } else {
                workspace.text_input_focus.clear();
            }
            bridge.snapshot()
        }
        "daw.project.save_bundle" => {
            let path = if let Some(raw) = params.get("path").and_then(Value::as_str) {
                PathBuf::from(raw)
            } else {
                let file_name = params
                    .get("file_name")
                    .and_then(Value::as_str)
                    .unwrap_or("unbound-daw-project.udaw");
                default_export_dir.join(file_name)
            };
            let (saved_path, manifest) = bridge.save_project_bundle(&path)?;
            let project_name = bridge.active_project().name.as_str().to_string();
            let file_name = saved_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unbound-daw-project.udaw");
            workspace.project_bundle =
                ProjectBundleUiSummary::from_saved_manifest(project_name, &manifest);
            workspace.layout.toast_notice = Some(build_bundle_saved_toast(file_name, &manifest));
            bridge.snapshot()
        }
        "daw.project.load_bundle" => {
            let path = if let Some(raw) = params.get("path").and_then(Value::as_str) {
                PathBuf::from(raw)
            } else {
                let file_name = params
                    .get("file_name")
                    .and_then(Value::as_str)
                    .unwrap_or("unbound-daw-project.udaw");
                default_export_dir.join(file_name)
            };
            let loaded = bridge.load_project_bundle(&path)?;
            let project_name = loaded.outcome.project.name.as_str().to_string();
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unbound-daw-project.udaw");
            workspace.project_bundle =
                ProjectBundleUiSummary::from_loaded_bundle(project_name, &loaded);
            workspace.layout.toast_notice = Some(build_bundle_loaded_toast(file_name, &loaded));
            workspace.waveform_peaks = bridge.waveform_peaks();
            bridge.snapshot()
        }
        "daw.audio_input.cycle" => {
            let (devices, selected) = bridge.cycle_audio_input_device();
            workspace.audio_input_devices = devices;
            workspace.selected_audio_input_id = selected;
            bridge.snapshot()
        }
        "daw.audio_record.arm" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let monitor = params
                .get("monitor_input")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let st = bridge.audio_record_arm(track_id, monitor)?;
            workspace.audio_record_state = st;
            bridge.snapshot()
        }
        "daw.audio_record.start" => {
            let start_tick = params
                .get("start_tick")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let st = bridge.audio_record_start(start_tick)?;
            if let Some(toast) = build_audio_record_failed_toast(&st) {
                workspace.layout.toast_notice = Some(toast);
            }
            workspace.audio_record_state = st;
            bridge.snapshot()
        }
        "daw.audio_record.inject_sine" => {
            let freq_hz = params
                .get("freq_hz")
                .and_then(Value::as_f64)
                .unwrap_or(440.0) as f32;
            let frames = params.get("frames").and_then(Value::as_u64).unwrap_or(4800) as usize;
            let amplitude = params
                .get("amplitude")
                .and_then(Value::as_f64)
                .unwrap_or(0.35) as f32;
            let st = bridge.audio_record_inject_sine(freq_hz, frames, amplitude)?;
            workspace.audio_record_state = st;
            bridge.snapshot()
        }
        "daw.audio_record.stop" => {
            let st = bridge.audio_record_stop_and_commit()?;
            workspace.audio_record_state = st;
            workspace.waveform_peaks = bridge.waveform_peaks();
            bridge.snapshot()
        }
        "daw.audio_record.reset" => {
            workspace.audio_record_state = bridge.audio_record_reset();
            bridge.snapshot()
        }
        "daw.midi.hotplug.simulate" => {
            let action = req_str(params, "action")?;
            let port_id = req_str(params, "port_id")?;
            let display_name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("外接 MIDI 键盘");
            let events = bridge.simulate_midi_hotplug(action, port_id, display_name)?;
            if let Some(last) = events.last() {
                let notice = MidiHotplugNotice::from_event(last);
                workspace.layout.toast_notice = Some(notice.to_toast_notice());
                workspace.last_midi_hotplug = Some(notice);
            }
            workspace.midi_recording = Some(bridge.midi_recording_snapshot());
            bridge.snapshot()
        }
        _ => return Ok(None),
    };
    Ok(Some(snapshot))
}
