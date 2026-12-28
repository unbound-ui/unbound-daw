use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, NoteId, PatchNodeId, SendId, TrackId,
};
use unbound_daw_core::patch::{FiniteF64, ParamKey};
use unbound_daw_dsp::NODE_KIND_FX_SVF_FILTER;

use crate::bridge::{BridgeError, EngineSnapshot, SynthParamKey, UiEngineBridge, UiEngineCommand};
use crate::control::actions::{
    destructive_cmd, dispatch_ws_tx, mutating_cmd, readonly_cmd, req_f64, req_str, req_u64,
    resolve_target_track, resolve_track_id,
};
use crate::views::WorkspaceViewState;
use crate::views::viewmodel::{
    NoteUpdateSpec, QuantizeGrid, WorkspaceAction, compile_workspace_action,
};

pub(crate) fn automation_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        readonly_cmd(
            "daw.automation.toggle",
            "切换时间轴自动化曲线层显示开关",
            json!({ "type": "object", "properties": { "enabled": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.automation.ensure_lane",
            "为指定音轨创建或选中自动化曲线轨",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "target": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.automation.upsert_point",
            "新增或更新自动化曲线关键帧",
            json!({ "type": "object", "required": ["tick", "value"], "properties": { "lane_id": { "type": "integer" }, "point_id": { "type": "integer" }, "tick": { "type": "integer" }, "value": { "type": "number" }, "curve": { "type": "string" } } }),
        ),
        destructive_cmd(
            "daw.automation.remove_point",
            "删除指定自动化曲线关键帧",
            json!({ "type": "object", "required": ["point_id"], "properties": { "lane_id": { "type": "integer" }, "point_id": { "type": "integer" } } }),
        ),
    ]
}

fn parse_automation_curve(raw: Option<&str>) -> AutomationCurve {
    match raw.unwrap_or("linear").trim().to_ascii_lowercase().as_str() {
        "step" => AutomationCurve::Step,
        "exponential" | "exp" => AutomationCurve::Exponential {
            tension: FiniteF64::new(0.35).unwrap_or_else(|_| unreachable!()),
        },
        _ => AutomationCurve::Linear,
    }
}

fn resolve_automation_target(
    bridge: &dyn UiEngineBridge,
    track_id: TrackId,
    raw_target: Option<&str>,
) -> Result<AutomationTarget, BridgeError> {
    let kind = raw_target
        .unwrap_or("track_gain_db")
        .trim()
        .to_ascii_lowercase();
    match kind.as_str() {
        "track_gain_db" | "gain" | "gain_db" | "音量" => {
            Ok(AutomationTarget::TrackGainDb { track_id })
        }
        "track_pan" | "pan" | "声像" => Ok(AutomationTarget::TrackPan { track_id }),
        "cutoff_hz" | "cutoff" | "resonance" | "q" => {
            let project = bridge.active_project();
            let track = project
                .tracks
                .get(&track_id)
                .ok_or_else(|| BridgeError::InvalidParam("指定音轨不存在".to_string()))?;
            let node_id = track
                .patch
                .nodes
                .values()
                .find(|n| n.kind.as_str() == NODE_KIND_FX_SVF_FILTER)
                .or_else(|| track.patch.nodes.values().next())
                .map(|n| n.id)
                .ok_or_else(|| BridgeError::InvalidParam("目标音轨未找到效果节点".to_string()))?;
            let param_name = if kind == "resonance" || kind == "q" {
                "resonance"
            } else {
                "cutoff_hz"
            };
            let param_key = ParamKey::new(param_name)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            Ok(AutomationTarget::TrackNodeParam {
                track_id,
                node_id,
                param_key,
            })
        }
        other => Err(BridgeError::InvalidParam(format!(
            "未知自动化目标参数：{other}"
        ))),
    }
}

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    let snapshot = match name {
        "daw.mixer.set_gain" => {
            let track_id = resolve_track_id(bridge, params)?;
            let gain_db = req_f64(params, "gain_db")?;
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::SetTrackGainDb { track_id, gain_db },
            )?
        }
        "daw.mixer.set_pan" => {
            let track_id = resolve_track_id(bridge, params)?;
            let pan = req_f64(params, "pan")?;
            dispatch_ws_tx(bridge, &WorkspaceAction::SetTrackPan { track_id, pan })?
        }
        "daw.mixer.set_send" => {
            let track_id = resolve_track_id(bridge, params)?;
            let send_id = SendId::new(req_u64(params, "send_id")?);
            if let Some(gain_db) = params.get("gain_db").and_then(Value::as_f64) {
                dispatch_ws_tx(
                    bridge,
                    &WorkspaceAction::SetTrackSendGainDb {
                        track_id,
                        send_id,
                        gain_db,
                    },
                )?
            } else {
                dispatch_ws_tx(
                    bridge,
                    &WorkspaceAction::ToggleTrackSendEnabled { track_id, send_id },
                )?
            }
        }
        "daw.synth.set_param" => {
            let key_raw = req_str(params, "key")?;
            let key = SynthParamKey::parse(key_raw)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未知合成器参数：{key_raw}")))?;
            bridge.dispatch(UiEngineCommand::SetSynthParam {
                key,
                value: req_f64(params, "value")?,
                actor: Actor::Agent,
            })?
        }
        "daw.fx.set_param" => bridge.dispatch(UiEngineCommand::SetNodeFloatParam {
            track_id: TrackId::new(req_u64(params, "track_id")?),
            node_id: PatchNodeId::new(req_u64(params, "node_id")?),
            param_key: req_str(params, "key")?.to_string(),
            value: req_f64(params, "value")?,
            actor: Actor::Agent,
        })?,
        "daw.fx.set_bypass" => {
            let bypass = params
                .get("bypass")
                .and_then(Value::as_bool)
                .ok_or_else(|| BridgeError::InvalidParam("缺少旁路布尔值 bypass".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetNodeBypass {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                node_id: PatchNodeId::new(req_u64(params, "node_id")?),
                bypass,
                actor: Actor::Agent,
            })?
        }
        "daw.track.add" => {
            let track_name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("新音轨")
                .to_string();
            let color_index = params
                .get("color_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u8;
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::AddTrack {
                    name: track_name,
                    color_index,
                },
            )?
        }
        "daw.track.remove" => {
            let track_id = TrackId::new(req_u64(params, "track_id")?);
            dispatch_ws_tx(bridge, &WorkspaceAction::RemoveTrack { track_id })?
        }
        "daw.track.select" => {
            let track_index = req_u64(params, "track_index")? as usize;
            let snap = bridge.dispatch(UiEngineCommand::SelectTrack(track_index))?;
            if let Some(track) = snap.tracks.get(snap.active_track_index) {
                workspace.timeline.selected_track_id = Some(TrackId::new(track.id));
            }
            snap
        }
        "daw.clip.split" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::SplitMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                clip_id: ClipId::new(req_u64(params, "clip_id")?),
                split_tick: req_u64(params, "split_tick")?,
            },
        )?,
        "daw.clip.duplicate" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::DuplicateMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                source_clip_id: ClipId::new(req_u64(params, "clip_id")?),
                target_start_tick: req_u64(params, "target_start_tick")?,
            },
        )?,
        "daw.clip.move" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::MoveMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                clip_id: ClipId::new(req_u64(params, "clip_id")?),
                start_tick: req_u64(params, "start_tick")?,
                duration_ticks: req_u64(params, "duration_ticks")?,
            },
        )?,
        "daw.note.add" => {
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效 pitch".to_string()))?;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::AddMidiNote {
                    track_id: TrackId::new(req_u64(params, "track_id")?),
                    clip_id: ClipId::new(req_u64(params, "clip_id")?),
                    start_offset: req_u64(params, "start_offset")?,
                    duration: req_u64(params, "duration")?,
                    pitch,
                    velocity,
                },
            )?
        }
        "daw.note.update" => {
            if let Some(grid_idx) = params.get("quantize_index").and_then(Value::as_u64) {
                workspace.piano_roll.quantize_grid = QuantizeGrid::from_index(grid_idx as usize);
            }
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::BatchUpdateMidiNotes {
                    track_id: TrackId::new(req_u64(params, "track_id")?),
                    clip_id: ClipId::new(req_u64(params, "clip_id")?),
                    updates: vec![NoteUpdateSpec {
                        note_id: NoteId::new(req_u64(params, "note_id")?),
                        start_offset: params.get("start_offset").and_then(Value::as_u64),
                        duration: params.get("duration").and_then(Value::as_u64),
                        pitch: params
                            .get("pitch")
                            .and_then(Value::as_u64)
                            .and_then(|v| u8::try_from(v).ok()),
                        velocity: params
                            .get("velocity")
                            .and_then(Value::as_u64)
                            .and_then(|v| u8::try_from(v).ok()),
                    }],
                },
            )?
        }
        "daw.automation.toggle" => {
            let desired = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(!workspace.timeline.automation.visible);
            workspace.timeline.automation.visible = desired;
            if desired && workspace.timeline.automation.selected_lane_id.is_none() {
                let project = bridge.active_project();
                workspace.timeline.automation.selected_lane_id =
                    project.automation_lanes.keys().next().copied();
            }
            bridge.snapshot()
        }
        "daw.automation.ensure_lane" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let target = resolve_automation_target(
                bridge,
                track_id,
                params.get("target").and_then(Value::as_str),
            )?;
            let project = bridge.active_project();
            let action = WorkspaceAction::EnsureTrackAutomationLane {
                track_id,
                target: target.clone(),
            };
            if let Some(tx) = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            {
                let _ = bridge.dispatch_transaction(tx)?;
            }
            let updated = bridge.active_project();
            let lane_id = updated
                .automation_lanes
                .values()
                .find(|l| l.target == target)
                .map(|l| l.id);
            workspace.timeline.automation.visible = true;
            workspace.timeline.automation.select_lane(lane_id);
            bridge.snapshot()
        }
        "daw.automation.upsert_point" => {
            let project = bridge.active_project();
            let lane_id = params
                .get("lane_id")
                .and_then(Value::as_u64)
                .map(AutomationLaneId::new)
                .or(workspace.timeline.automation.selected_lane_id)
                .or_else(|| project.automation_lanes.keys().next().copied())
                .ok_or_else(|| BridgeError::InvalidParam("未找到目标自动化轨".to_string()))?;
            let tick = req_u64(params, "tick")?;
            let value = req_f64(params, "value")?;
            let point_id = params
                .get("point_id")
                .and_then(Value::as_u64)
                .map(AutomationPointId::new);
            let curve = parse_automation_curve(params.get("curve").and_then(Value::as_str));
            let action = WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id,
                tick,
                value,
                curve,
            };
            let tx = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .ok_or_else(|| BridgeError::InvalidParam("无法编译自动化关键帧事务".to_string()))?;
            let snap = bridge.dispatch_transaction(tx)?;
            workspace.timeline.automation.visible = true;
            workspace.timeline.automation.selected_lane_id = Some(lane_id);
            snap
        }
        "daw.automation.remove_point" => {
            let project = bridge.active_project();
            let lane_id = params
                .get("lane_id")
                .and_then(Value::as_u64)
                .map(AutomationLaneId::new)
                .or(workspace.timeline.automation.selected_lane_id)
                .or_else(|| project.automation_lanes.keys().next().copied())
                .ok_or_else(|| BridgeError::InvalidParam("未找到目标自动化轨".to_string()))?;
            let point_id = AutomationPointId::new(req_u64(params, "point_id")?);
            let action = WorkspaceAction::RemoveAutomationPoint { lane_id, point_id };
            let tx = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .ok_or_else(|| BridgeError::InvalidParam("无法编译删除关键帧事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        _ => return Ok(None),
    };
    Ok(Some(snapshot))
}
