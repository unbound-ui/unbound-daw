use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::preset_library::PresetKind;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{mutating_cmd, readonly_cmd, req_str};
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;
use crate::views::mastering_rack::{MasteringPresetKind, MasteringRackAction};
use crate::views::sampler_matrix::{SamplerMatrixAction, SamplerMatrixMode};

pub fn m3_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        readonly_cmd(
            "daw.m3.sampler.open",
            "打开多采样器与鼓机矩阵面板，并可选切换工作模式",
            json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["multi_sampler", "drum_pad_16"] }
                }
            }),
        ),
        mutating_cmd(
            "daw.m3.sampler.action",
            "在白盒多采样器与鼓机矩阵上执行交互动作",
            json!({
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "mode_multi",
                            "mode_drum",
                            "trigger_pad",
                            "toggle_loop",
                            "cycle_rr",
                            "cycle_choke",
                            "undo",
                            "redo",
                            "reset_zone"
                        ]
                    },
                    "pad_index": { "type": "integer", "minimum": 0, "maximum": 15 }
                }
            }),
        ),
        readonly_cmd(
            "daw.m3.mastering.open",
            "打开母带混音链、侧链路由与参数宏控制面板",
            json!({
                "type": "object",
                "properties": {
                    "preset": { "type": "string", "enum": ["streaming_balanced", "warm_tape", "high_dynamic_acoustic"] }
                }
            }),
        ),
        mutating_cmd(
            "daw.m3.mastering.action",
            "在母带混音链与参数宏面板上执行调节动作",
            json!({
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "apply_preset",
                            "set_sidechain",
                            "clear_sidechain",
                            "set_macro",
                            "reset_all_macros",
                            "toggle_eq_band",
                            "undo",
                            "redo"
                        ]
                    },
                    "preset": { "type": "string", "enum": ["streaming_balanced", "warm_tape", "high_dynamic_acoustic"] },
                    "source_id": { "type": "integer", "minimum": 1 },
                    "slot": { "type": "integer", "minimum": 0, "maximum": 7 },
                    "value": { "type": "number", "minimum": 0.0, "maximum": 1.0 }
                }
            }),
        ),
        readonly_cmd(
            "daw.m3.presets.open",
            "打开白盒音色、鼓组与母带预设库面板",
            json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["synth_patch", "drum_sampler", "mastering_chain"] },
                    "keyword": { "type": "string" }
                }
            }),
        ),
        mutating_cmd(
            "daw.m3.presets.load",
            "按编号载入白盒预设并同步至对应面板与实时链路",
            json!({
                "type": "object",
                "required": ["preset_id"],
                "properties": {
                    "preset_id": { "type": "string" }
                }
            }),
        ),
    ]
}

fn parse_mastering_preset(raw: &str) -> Result<MasteringPresetKind, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "streaming_balanced" | "流媒体均衡" => Ok(MasteringPresetKind::StreamingBalanced),
        "warm_tape" | "暖磁带" => Ok(MasteringPresetKind::WarmTape),
        "high_dynamic_acoustic" | "高动态原声" => Ok(MasteringPresetKind::HighDynamicAcoustic),
        _ => Err(BridgeError::InvalidParam(format!("未知母带预设：{raw}"))),
    }
}

fn parse_preset_kind(raw: &str) -> Option<PresetKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "synth_patch" | "合成音色" => Some(PresetKind::SynthPatch),
        "drum_sampler" | "鼓组采样" => Some(PresetKind::DrumSamplerKit),
        "mastering_chain" | "母带链路" => Some(PresetKind::MasteringChain),
        _ => None,
    }
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.m3.sampler.open" => {
            workspace.layout.select_sampler_tab();
            if let Some(mode) = params.get("mode").and_then(Value::as_str) {
                let target = match mode {
                    "drum_pad_16" | "鼓机" => SamplerMatrixMode::DrumPad16,
                    _ => SamplerMatrixMode::MultiSampler,
                };
                let _ = bridge.execute_sampler_matrix_action(
                    &mut workspace.sampler_matrix,
                    SamplerMatrixAction::SwitchMode(target),
                )?;
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m3.sampler.action" => {
            workspace.layout.select_sampler_tab();
            let raw_action = req_str(params, "action")?;
            let action = match raw_action {
                "mode_multi" => SamplerMatrixAction::SwitchMode(SamplerMatrixMode::MultiSampler),
                "mode_drum" => SamplerMatrixAction::SwitchMode(SamplerMatrixMode::DrumPad16),
                "trigger_pad" => {
                    let pad = params
                        .get("pad_index")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        .min(15) as u8;
                    SamplerMatrixAction::TriggerPad(pad)
                }
                "toggle_loop" => SamplerMatrixAction::ToggleLoop,
                "cycle_rr" => SamplerMatrixAction::CycleRoundRobinGroup,
                "cycle_choke" => SamplerMatrixAction::CycleChokeGroup,
                "undo" => SamplerMatrixAction::Undo,
                "redo" => SamplerMatrixAction::Redo,
                "reset_zone" => SamplerMatrixAction::ResetSelectedZone,
                _ => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知采样矩阵操作：{raw_action}"
                    )));
                }
            };
            let _ = bridge.execute_sampler_matrix_action(&mut workspace.sampler_matrix, action)?;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: workspace.sampler_matrix.status_notice.clone(),
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        "daw.m3.mastering.open" => {
            workspace.layout.select_mastering_tab();
            if let Some(raw_preset) = params.get("preset").and_then(Value::as_str) {
                let preset = parse_mastering_preset(raw_preset)?;
                let _ = bridge.execute_mastering_rack_action(
                    &mut workspace.mastering_rack,
                    MasteringRackAction::SelectPreset(preset),
                )?;
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m3.mastering.action" => {
            workspace.layout.select_mastering_tab();
            let raw_action = req_str(params, "action")?;
            match raw_action {
                "undo" => {
                    let _ = bridge.undo_m3()?;
                    return Ok(Some(bridge.snapshot()));
                }
                "redo" => {
                    let _ = bridge.redo_m3()?;
                    return Ok(Some(bridge.snapshot()));
                }
                _ => {}
            }
            let action = match raw_action {
                "apply_preset" => {
                    let preset = parse_mastering_preset(req_str(params, "preset")?)?;
                    MasteringRackAction::SelectPreset(preset)
                }
                "set_sidechain" => {
                    let source_id = params
                        .get("source_id")
                        .and_then(Value::as_u64)
                        .unwrap_or(101);
                    MasteringRackAction::SelectSidechainSource(source_id)
                }
                "clear_sidechain" => MasteringRackAction::ClearSidechainSource,
                "set_macro" => {
                    let slot_index = params
                        .get("slot")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        .min(7) as u8;
                    let value = params
                        .get("value")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.5)
                        .clamp(0.0, 1.0);
                    MasteringRackAction::SetMacroValue { slot_index, value }
                }
                "reset_all_macros" => MasteringRackAction::ResetAllMacros,
                "toggle_eq_band" => {
                    let band_id = params.get("band_id").and_then(Value::as_u64).unwrap_or(1) as u32;
                    MasteringRackAction::ToggleEqBand(band_id)
                }
                _ => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知母带链路操作：{raw_action}"
                    )));
                }
            };
            let _ = bridge.execute_mastering_rack_action(&mut workspace.mastering_rack, action)?;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: workspace.mastering_rack.status_message.clone(),
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        "daw.m3.presets.open" => {
            workspace.layout.select_presets_tab();
            if let Some(raw_kind) = params.get("kind").and_then(Value::as_str) {
                workspace.preset_browser.active_kind_filter = parse_preset_kind(raw_kind);
            }
            if let Some(kw) = params.get("keyword").and_then(Value::as_str) {
                workspace.preset_browser.search_text = kw.to_string();
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m3.presets.load" => {
            workspace.layout.select_presets_tab();
            let preset_id = req_str(params, "preset_id")?;
            let msg = bridge.load_m3_preset(
                preset_id,
                &mut workspace.mastering_rack,
                &mut workspace.sampler_matrix,
            )?;
            workspace.preset_browser.selected_preset_id = Some(preset_id.to_string());
            workspace.preset_browser.status_message = msg.clone();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: msg,
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
