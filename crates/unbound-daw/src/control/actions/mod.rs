pub mod e6;
pub mod e7;
pub mod e8;
pub mod edit;
pub mod file_dialog;
pub mod hardware_prefs;
pub mod m2;
pub mod m3;
pub mod m4;
pub mod m5;
pub mod midi_audio;
pub mod mix_collab;
pub mod project_archive;
pub mod streaming_delivery;
pub mod transport;

use std::path::Path;

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ControlCommandSpec};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::TrackId;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::views::WorkspaceViewState;
use crate::views::viewmodel::{WorkspaceAction, compile_workspace_action};

#[derive(Debug, Clone, PartialEq)]
pub struct ControlActionResult {
    pub snapshot: EngineSnapshot,
    pub theme: ThemeKind,
}

pub(crate) fn readonly_cmd(
    name: &str,
    description: &str,
    params_schema: Value,
) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::ReadOnly,
        params_schema,
    }
}

pub(crate) fn mutating_cmd(
    name: &str,
    description: &str,
    params_schema: Value,
) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::Mutating,
        params_schema,
    }
}

pub(crate) fn destructive_cmd(
    name: &str,
    description: &str,
    params_schema: Value,
) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::Destructive,
        params_schema,
    }
}

pub(crate) fn empty_schema() -> Value {
    json!({ "type": "object", "properties": {} })
}

pub(crate) fn req_u64(params: &Value, key: &str) -> Result<u64, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

pub(crate) fn req_f64(params: &Value, key: &str) -> Result<f64, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

pub(crate) fn req_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

pub(crate) fn dispatch_ws_tx(
    bridge: &mut dyn UiEngineBridge,
    action: &WorkspaceAction,
) -> Result<EngineSnapshot, BridgeError> {
    let project = bridge.active_project();
    let tx = compile_workspace_action(&project, action, Actor::Agent)
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
        .ok_or_else(|| BridgeError::InvalidParam("无法编译工作区事务".to_string()))?;
    bridge.dispatch_transaction(tx)
}

pub(crate) fn resolve_track_id(
    bridge: &dyn UiEngineBridge,
    params: &Value,
) -> Result<TrackId, BridgeError> {
    if let Some(raw_id) = params.get("track_id").and_then(Value::as_u64) {
        return Ok(TrackId::new(raw_id));
    }
    if let Some(index) = params.get("track_index").and_then(Value::as_u64) {
        let project = bridge.active_project();
        return project
            .tracks
            .keys()
            .nth(index as usize)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index as usize));
    }
    Err(BridgeError::InvalidParam(
        "缺少有效的 track_id 或 track_index".to_string(),
    ))
}

pub(crate) fn resolve_target_track(
    bridge: &dyn UiEngineBridge,
    workspace: &WorkspaceViewState,
    params: &Value,
) -> Result<TrackId, BridgeError> {
    if let Some(raw_id) = params.get("track_id").and_then(Value::as_u64) {
        return Ok(TrackId::new(raw_id));
    }
    let project = bridge.active_project();
    if let Some(index) = params.get("track_index").and_then(Value::as_u64) {
        return project
            .tracks
            .keys()
            .nth(index as usize)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index as usize));
    }
    workspace
        .timeline
        .selected_track_id
        .or_else(|| project.tracks.keys().next().copied())
        .ok_or_else(|| BridgeError::InvalidParam("当前工程无可操作音轨".to_string()))
}

pub fn extra_control_commands() -> Vec<ControlCommandSpec> {
    let mut cmds = Vec::new();
    cmds.extend(midi_audio::midi_audio_control_commands());
    cmds.extend(edit::automation_control_commands());
    cmds.extend(mix_collab::sound_match_and_automix_control_commands());
    cmds.extend(file_dialog::file_dialog_control_commands());
    cmds.extend(e6::e6_control_commands());
    cmds.extend(e7::e7_control_commands());
    cmds.extend(e8::e8_control_commands());
    cmds.extend(m2::m2_control_commands());
    cmds.extend(m3::m3_control_commands());
    cmds.extend(m4::m4_control_commands());
    cmds.extend(m5::m5_control_commands());
    cmds.extend(hardware_prefs::hardware_prefs_control_commands());
    cmds.extend(project_archive::project_archive_control_commands());
    cmds.extend(streaming_delivery::streaming_delivery_control_commands());
    cmds
}

pub fn execute_control_action(
    bridge: &mut dyn UiEngineBridge,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<ControlActionResult, BridgeError> {
    let mut workspace = WorkspaceViewState::default();
    execute_workspace_control_action(
        bridge,
        &mut workspace,
        current_theme,
        default_export_dir,
        name,
        params,
    )
}

pub fn execute_workspace_control_action(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<ControlActionResult, BridgeError> {
    if let Some(res) = transport::try_execute(
        bridge,
        workspace,
        current_theme,
        default_export_dir,
        name,
        params,
    )? {
        return Ok(res);
    }
    if let Some(snapshot) = edit::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) =
        mix_collab::try_execute(bridge, workspace, default_export_dir, name, params)?
    {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) =
        midi_audio::try_execute(bridge, workspace, default_export_dir, name, params)?
    {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) =
        file_dialog::try_execute(bridge, workspace, default_export_dir, name, params)?
    {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = e6::try_execute(bridge, workspace, default_export_dir, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = e7::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = e8::try_execute(bridge, workspace, current_theme, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = m2::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = m3::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = m4::try_execute(bridge, workspace, default_export_dir, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = m5::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) = hardware_prefs::try_execute(bridge, workspace, name, params)? {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) =
        project_archive::try_execute(bridge, workspace, default_export_dir, name, params)?
    {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    if let Some(snapshot) =
        streaming_delivery::try_execute(bridge, workspace, default_export_dir, name, params)?
    {
        return Ok(ControlActionResult {
            snapshot,
            theme: current_theme,
        });
    }
    Err(BridgeError::InvalidParam(format!("未知控制指令：{name}")))
}
