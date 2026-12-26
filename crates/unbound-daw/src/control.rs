use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_app::{CommandRisk, ControlCommandSpec};
use unbound_daw_core::bus::Actor;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamKey,
    SynthParamsSnapshot, TransportState, UiEngineBridge, UiEngineCommand,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, parse_theme_value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlInspectSummary {
    pub project_name: String,
    pub project_revision: u64,
    pub theme: String,
    pub engine_status: EngineStatus,
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub bpm: f32,
    pub position: String,
    pub playhead_tick: u64,
    pub meters: MeterLevels,
    pub active_track_index: usize,
    pub track_count: usize,
    pub synth_params: SynthParamsSnapshot,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub export_state: ExportState,
    pub last_actor: Option<String>,
}

impl ControlInspectSummary {
    pub fn from_snapshot(snapshot: &EngineSnapshot, theme: ThemeKind) -> Self {
        Self {
            project_name: snapshot.project_name.clone(),
            project_revision: snapshot.project_revision,
            theme: theme_label(theme).to_string(),
            engine_status: snapshot.status,
            transport: snapshot.transport,
            loop_enabled: snapshot.loop_enabled,
            bpm: snapshot.bpm(),
            position: snapshot.formatted_position(),
            playhead_tick: snapshot.playhead_tick,
            meters: snapshot.meters,
            active_track_index: snapshot.active_track_index,
            track_count: snapshot.tracks.len(),
            synth_params: snapshot.synth_params,
            can_undo: snapshot.can_undo,
            can_redo: snapshot.can_redo,
            undo_depth: snapshot.undo_depth,
            redo_depth: snapshot.redo_depth,
            export_state: snapshot.export_state.clone(),
            last_actor: snapshot.last_actor.clone(),
        }
    }
}

pub fn theme_label(theme: ThemeKind) -> &'static str {
    match theme {
        ThemeKind::Light => "light",
        ThemeKind::Dark | ThemeKind::HighContrast => "dark",
    }
}

pub fn daw_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        ControlCommandSpec {
            name: "daw.transport.play".to_string(),
            description: "开始播放当前工程".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.transport.stop".to_string(),
            description: "停止播放并归零播放头".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.transport.seek".to_string(),
            description: "定位播放头到指定音乐刻度".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["tick"],
                "properties": { "tick": { "type": "integer", "minimum": 0 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.transport.loop".to_string(),
            description: "设置或切换循环播放开关".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": { "enabled": { "type": "boolean" } }
            }),
        },
        ControlCommandSpec {
            name: "daw.transport.bpm".to_string(),
            description: "设置工程速度 BPM".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["bpm"],
                "properties": { "bpm": { "type": "number", "minimum": 20, "maximum": 400 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.synth.set_param".to_string(),
            description: "修改当前轨道白盒合成器参数".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["key", "value"],
                "properties": {
                    "key": { "type": "string" },
                    "value": { "type": "number" }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.live.note_on".to_string(),
            description: "触发实时试奏音符".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["pitch"],
                "properties": {
                    "track_index": { "type": "integer", "minimum": 0 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                    "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.live.note_off".to_string(),
            description: "释放实时试奏音符".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["pitch"],
                "properties": {
                    "track_index": { "type": "integer", "minimum": 0 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.history.undo".to_string(),
            description: "撤销最近一次工程变更".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.history.redo".to_string(),
            description: "重做最近一次撤销的工程变更".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.export.wav".to_string(),
            description: "导出当前工程为立体声 WAV 文件".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": { "file_name": { "type": "string" } }
            }),
        },
        ControlCommandSpec {
            name: "daw.theme.set".to_string(),
            description: "切换应用明暗主题".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["theme"],
                "properties": { "theme": { "type": "string", "enum": ["dark", "light"] } }
            }),
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlActionResult {
    pub snapshot: EngineSnapshot,
    pub theme: ThemeKind,
}

pub fn execute_control_action(
    bridge: &mut dyn UiEngineBridge,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<ControlActionResult, BridgeError> {
    let mut theme = current_theme;
    let snapshot = match name {
        "daw.transport.play" => bridge.dispatch(UiEngineCommand::Play)?,
        "daw.transport.stop" => bridge.dispatch(UiEngineCommand::Stop)?,
        "daw.transport.seek" => {
            let tick = params
                .get("tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 tick 位置".to_string()))?;
            bridge.dispatch(UiEngineCommand::SeekTick(tick))?
        }
        "daw.transport.loop" => {
            if let Some(enabled) = params.get("enabled").and_then(Value::as_bool) {
                bridge.dispatch(UiEngineCommand::SetLoop(enabled))?
            } else {
                bridge.dispatch(UiEngineCommand::ToggleLoop)?
            }
        }
        "daw.transport.bpm" => {
            let bpm = params
                .get("bpm")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 bpm 数值".to_string()))?;
            let bpm_milli = (bpm * 1_000.0).round() as u32;
            bridge.dispatch(UiEngineCommand::SetBpmMilli {
                bpm_milli,
                actor: Actor::Agent,
            })?
        }
        "daw.synth.set_param" => {
            let key_raw = params
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数键名 key".to_string()))?;
            let key = SynthParamKey::parse(key_raw)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未知合成器参数：{key_raw}")))?;
            let value = params
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数数值 value".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetSynthParam {
                key,
                value,
                actor: Actor::Agent,
            })?
        }
        "daw.live.note_on" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            bridge.dispatch(UiEngineCommand::LiveNoteOn {
                track_index,
                pitch,
                velocity,
            })?
        }
        "daw.live.note_off" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
            bridge.dispatch(UiEngineCommand::LiveNoteOff { track_index, pitch })?
        }
        "daw.history.undo" => bridge.dispatch(UiEngineCommand::Undo)?,
        "daw.history.redo" => bridge.dispatch(UiEngineCommand::Redo)?,
        "daw.export.wav" => {
            let file_name = params
                .get("file_name")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_EXPORT_FILE_NAME)
                .to_string();
            bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: default_export_dir.to_path_buf(),
                file_name,
            })?
        }
        "daw.theme.set" => {
            let raw = params
                .get("theme")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少主题值 theme".to_string()))?;
            theme =
                parse_theme_value(raw).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            bridge.snapshot()
        }
        other => {
            return Err(BridgeError::InvalidParam(format!("未知控制指令：{other}")));
        }
    };

    Ok(ControlActionResult { snapshot, theme })
}
