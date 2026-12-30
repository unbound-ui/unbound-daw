use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::audio_backend::hardware_prefs::{
    CTL_HARDWARE_PREFS_GET, CTL_HARDWARE_PREFS_REFRESH, CTL_HARDWARE_PREFS_RESET,
    CTL_HARDWARE_PREFS_SAVE, CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES, CTL_HARDWARE_PREFS_SET_INPUT,
    CTL_HARDWARE_PREFS_SET_MIDI_PORT, CTL_HARDWARE_PREFS_SET_OUTPUT,
    CTL_HARDWARE_PREFS_SET_SAMPLE_RATE, CTL_HARDWARE_PREFS_TRIGGER_TONE,
    hardware_prefs_control_commands as bridge_hw_commands,
};
use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::mutating_cmd;
use crate::views::WorkspaceViewState;

pub fn hardware_prefs_control_commands() -> Vec<ControlCommandSpec> {
    let mut cmds = vec![
        mutating_cmd(
            "daw.hardware_prefs.open",
            "打开硬件与音频偏好设置弹窗并同步设备快照",
            json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        ),
        mutating_cmd(
            "daw.hardware_prefs.close",
            "关闭硬件与音频偏好设置弹窗",
            json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        ),
    ];
    cmds.extend(bridge_hw_commands());
    cmds
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.hardware_prefs.open" => {
            if let Some(snap) = bridge.hardware_prefs_snapshot() {
                workspace.hardware_prefs.sync_snapshot(snap);
            }
            workspace.layout.open_hardware_prefs();
            Ok(Some(bridge.snapshot()))
        }
        "daw.hardware_prefs.close" => {
            workspace.layout.hardware_prefs_open = false;
            Ok(Some(bridge.snapshot()))
        }
        CTL_HARDWARE_PREFS_GET
        | CTL_HARDWARE_PREFS_REFRESH
        | CTL_HARDWARE_PREFS_SET_OUTPUT
        | CTL_HARDWARE_PREFS_SET_INPUT
        | CTL_HARDWARE_PREFS_SET_SAMPLE_RATE
        | CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES
        | CTL_HARDWARE_PREFS_SET_MIDI_PORT
        | CTL_HARDWARE_PREFS_TRIGGER_TONE
        | CTL_HARDWARE_PREFS_SAVE
        | CTL_HARDWARE_PREFS_RESET => {
            let _ = bridge.execute_hardware_prefs_ctl(name, params)?;
            if let Some(snap) = bridge.hardware_prefs_snapshot() {
                workspace.hardware_prefs.sync_snapshot(snap);
            }
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
