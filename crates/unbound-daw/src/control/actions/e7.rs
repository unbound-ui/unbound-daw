use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::ClipId;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli, TempoCurve};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature};

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{
    destructive_cmd, mutating_cmd, readonly_cmd, req_f64, req_str, req_u64, resolve_target_track,
};
use crate::views::shortcuts::NativeFocusEvent;
use crate::views::{
    KEY_PARAM_NUMERIC_INPUT, KEY_PROJECT_TITLE_INPUT, KEY_TEMPO_BPM_INPUT, WorkspaceViewState,
    track_rename_input_key,
};

fn parse_tempo_curve(params: &Value) -> TempoCurve {
    match params
        .get("curve")
        .and_then(Value::as_str)
        .unwrap_or("step")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "linear" | "线性" => TempoCurve::Linear,
        _ => TempoCurve::Step,
    }
}

fn parse_beat_unit(denominator: u8) -> Result<BeatUnit, BridgeError> {
    match denominator {
        1 => Ok(BeatUnit::Whole),
        2 => Ok(BeatUnit::Half),
        4 => Ok(BeatUnit::Quarter),
        8 => Ok(BeatUnit::Eighth),
        16 => Ok(BeatUnit::Sixteenth),
        other => Err(BridgeError::InvalidParam(format!(
            "不支持的拍号分母：{other}"
        ))),
    }
}

fn parse_stretch_mode(raw: &str) -> Result<AudioStretchMode, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "关闭" => Ok(AudioStretchMode::Off),
        "wsola" | "平滑伸缩" => Ok(AudioStretchMode::Wsola),
        "transient_preserve" | "transient_phase_vocoder" | "transient" | "瞬态保留" => {
            Ok(AudioStretchMode::TransientPhaseVocoder)
        }
        other => Err(BridgeError::InvalidParam(format!(
            "不支持的伸缩模式：{other}"
        ))),
    }
}

fn resolve_widget_key_for_field(params: &Value) -> u64 {
    match params
        .get("field")
        .and_then(Value::as_str)
        .unwrap_or("tempo_bpm")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "project_title" => KEY_PROJECT_TITLE_INPUT,
        "param_numeric" => KEY_PARAM_NUMERIC_INPUT,
        "track_rename" => {
            let track_id = params.get("track_id").and_then(Value::as_u64).unwrap_or(1);
            track_rename_input_key(track_id)
        }
        _ => KEY_TEMPO_BPM_INPUT,
    }
}

pub fn e7_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        readonly_cmd(
            "daw.tempo_track.toggle",
            "展开或折叠速度与拍号轨面板",
            json!({ "type": "object", "properties": { "expanded": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.tempo.add_point",
            "在指定刻度新增速度变化点",
            json!({ "type": "object", "required": ["tick", "bpm"], "properties": { "tick": { "type": "integer", "minimum": 0 }, "bpm": { "type": "number", "minimum": 20, "maximum": 300 }, "curve": { "type": "string", "enum": ["step", "linear"] } } }),
        ),
        mutating_cmd(
            "daw.tempo.update_point",
            "更新指定刻度的速度变化点",
            json!({ "type": "object", "required": ["tick", "bpm"], "properties": { "tick": { "type": "integer", "minimum": 0 }, "bpm": { "type": "number", "minimum": 20, "maximum": 300 }, "curve": { "type": "string", "enum": ["step", "linear"] } } }),
        ),
        destructive_cmd(
            "daw.tempo.remove_point",
            "删除指定刻度的速度变化点",
            json!({ "type": "object", "required": ["tick"], "properties": { "tick": { "type": "integer", "minimum": 1 } } }),
        ),
        mutating_cmd(
            "daw.time_signature.add",
            "在指定刻度新增拍号标记",
            json!({ "type": "object", "required": ["tick", "numerator", "denominator"], "properties": { "tick": { "type": "integer", "minimum": 0 }, "numerator": { "type": "integer", "minimum": 1, "maximum": 32 }, "denominator": { "type": "integer", "enum": [1, 2, 4, 8, 16] } } }),
        ),
        destructive_cmd(
            "daw.time_signature.remove",
            "删除指定刻度的拍号标记",
            json!({ "type": "object", "required": ["tick"], "properties": { "tick": { "type": "integer", "minimum": 1 } } }),
        ),
        mutating_cmd(
            "daw.clip.stretch_mode",
            "设置音频片段时域伸缩模式与倍率",
            json!({ "type": "object", "required": ["mode"], "properties": { "track_id": { "type": "integer", "minimum": 1 }, "clip_id": { "type": "integer", "minimum": 1 }, "mode": { "type": "string", "enum": ["off", "wsola", "transient_preserve"] }, "ratio_milli": { "type": "integer", "minimum": 500, "maximum": 2000 } } }),
        ),
        readonly_cmd(
            "daw.focus.native_event",
            "触发原生文本输入框焦点或提交/取消事件",
            json!({ "type": "object", "required": ["event"], "properties": { "event": { "type": "string", "enum": ["focus", "blur", "commit", "cancel", "pointer_down_outside"] }, "field": { "type": "string", "enum": ["project_title", "tempo_bpm", "param_numeric", "track_rename"] }, "track_id": { "type": "integer", "minimum": 1 } } }),
        ),
    ]
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.tempo_track.toggle" => {
            workspace.tempo_track.expanded = params
                .get("expanded")
                .and_then(Value::as_bool)
                .unwrap_or(!workspace.tempo_track.expanded);
            Ok(Some(bridge.snapshot()))
        }
        "daw.tempo.add_point" => {
            let tick = req_u64(params, "tick")?;
            let bpm = req_f64(params, "bpm")?;
            let bpm_milli = BpmMilli::new((bpm * 1000.0).round() as u32)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let curve = parse_tempo_curve(params);
            workspace.tempo_track.pending_curve = curve;
            workspace.tempo_track.selected_tempo_tick = Some(tick);
            workspace.tempo_track.bpm_input_text = format!("{bpm:.1}");
            let snap = bridge.apply_tempo_write_op(
                TempoWriteOp::UpsertPoint {
                    tick: Tick::new(tick),
                    bpm_milli,
                    curve,
                },
                Actor::Agent,
            )?;
            Ok(Some(snap))
        }
        "daw.tempo.update_point" => {
            let tick = req_u64(params, "tick")?;
            let bpm = req_f64(params, "bpm")?;
            let bpm_milli = BpmMilli::new((bpm * 1000.0).round() as u32)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let curve = parse_tempo_curve(params);
            workspace.tempo_track.pending_curve = curve;
            workspace.tempo_track.selected_tempo_tick = Some(tick);
            let snap = bridge.apply_tempo_write_op(
                TempoWriteOp::UpsertPoint {
                    tick: Tick::new(tick),
                    bpm_milli,
                    curve,
                },
                Actor::Agent,
            )?;
            Ok(Some(snap))
        }
        "daw.tempo.remove_point" => {
            let tick = req_u64(params, "tick")?;
            if workspace.tempo_track.selected_tempo_tick == Some(tick) {
                workspace.tempo_track.selected_tempo_tick = None;
            }
            let snap = bridge.apply_tempo_write_op(
                TempoWriteOp::RemovePoint {
                    tick: Tick::new(tick),
                },
                Actor::Agent,
            )?;
            Ok(Some(snap))
        }
        "daw.time_signature.add" => {
            let tick = req_u64(params, "tick")?;
            let numerator = req_u64(params, "numerator")? as u8;
            let denominator = parse_beat_unit(req_u64(params, "denominator")? as u8)?;
            let time_signature = TimeSignature::new(numerator, denominator)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            workspace.tempo_track.selected_time_signature_tick = Some(tick);
            workspace.tempo_track.pending_ts_numerator = numerator;
            workspace.tempo_track.pending_ts_denominator = denominator.denominator();
            let snap = bridge.apply_time_signature_write_op(
                TimeSignatureWriteOp::UpsertPoint {
                    tick: Tick::new(tick),
                    time_signature,
                },
                Actor::Agent,
            )?;
            Ok(Some(snap))
        }
        "daw.time_signature.remove" => {
            let tick = req_u64(params, "tick")?;
            if workspace.tempo_track.selected_time_signature_tick == Some(tick) {
                workspace.tempo_track.selected_time_signature_tick = None;
            }
            let snap = bridge.apply_time_signature_write_op(
                TimeSignatureWriteOp::RemovePoint {
                    tick: Tick::new(tick),
                },
                Actor::Agent,
            )?;
            Ok(Some(snap))
        }
        "daw.clip.stretch_mode" => {
            let mode = parse_stretch_mode(req_str(params, "mode")?)?;
            workspace.tempo_track.selected_stretch_mode = mode;
            let ratio_milli = match params.get("ratio_milli").and_then(Value::as_u64) {
                Some(raw) => Some(
                    StretchRatioMilli::new(raw as u32)
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                ),
                None => None,
            };
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let clip_id = if let Some(raw_clip) = params.get("clip_id").and_then(Value::as_u64) {
                Some(ClipId::new(raw_clip))
            } else {
                let project = bridge.active_project();
                project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.audio_clips.keys().next().copied())
                    .map(|cid| ClipId::new(cid.get()))
            };
            if let Some(cid) = clip_id {
                let snap = bridge.set_audio_clip_stretch_mode(
                    track_id,
                    cid,
                    mode,
                    ratio_milli,
                    Actor::Agent,
                )?;
                Ok(Some(snap))
            } else {
                Ok(Some(bridge.snapshot()))
            }
        }
        "daw.focus.native_event" => {
            let event_name = req_str(params, "event")?.trim().to_ascii_lowercase();
            let widget_key = resolve_widget_key_for_field(params);
            let native_event = match event_name.as_str() {
                "focus" => NativeFocusEvent::Focus { widget_key },
                "blur" => NativeFocusEvent::Blur { widget_key },
                "commit" => NativeFocusEvent::Commit { widget_key },
                "cancel" => NativeFocusEvent::Cancel { widget_key },
                "pointer_down_outside" => NativeFocusEvent::PointerDownOutside,
                other => {
                    return Err(BridgeError::InvalidParam(format!(
                        "不支持的焦点事件：{other}"
                    )));
                }
            };
            let _ = workspace
                .text_input_focus
                .reduce_daw_focus_event(native_event);
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
