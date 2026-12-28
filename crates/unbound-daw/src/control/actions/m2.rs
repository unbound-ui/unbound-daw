use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::bus::Actor;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{mutating_cmd, readonly_cmd, req_str, resolve_target_track};
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;
use crate::views::piano_roll_expr::{ExpressionLaneKind, PianoRollExprAction};
use crate::views::timeline_elastic::{ElasticClipOverlayModel, TimelineElasticAction};

pub fn m2_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        readonly_cmd(
            "daw.m2.expr.open",
            "打开钢琴卷帘表情与演奏微调面板，并可选切换目标表情轨",
            json!({
                "type": "object",
                "properties": {
                    "lane": { "type": "string", "enum": ["velocity", "mod_wheel", "expression", "pitch_bend"] }
                }
            }),
        ),
        mutating_cmd(
            "daw.m2.expr.action",
            "在当前选中片段上执行表情轨或演奏微调动作",
            json!({
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "scale_up",
                            "scale_down",
                            "apply_ramp",
                            "apply_humanize",
                            "apply_legato",
                            "apply_scale_snap",
                            "toggle_scale_highlight",
                            "toggle_scale_snap",
                            "cycle_scale_kind",
                            "reset_lane"
                        ]
                    },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
        readonly_cmd(
            "daw.m2.elastic.open",
            "打开时间轴音频弹性编辑面板",
            json!({
                "type": "object",
                "properties": {
                    "seed_demo_if_empty": { "type": "boolean" },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
        mutating_cmd(
            "daw.m2.elastic.action",
            "在当前音频片段上执行弹性音频编辑动作",
            json!({
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "cycle_fade_curve",
                            "toggle_grid_snap",
                            "reset_selected_anchor",
                            "reset_all_anchors"
                        ]
                    },
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
    ]
}

fn parse_expr_lane(raw: &str) -> Result<ExpressionLaneKind, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "velocity" | "力度" => Ok(ExpressionLaneKind::Velocity),
        "mod_wheel" | "cc1" | "调制轮" => Ok(ExpressionLaneKind::ModWheel),
        "expression" | "cc11" | "表情" => Ok(ExpressionLaneKind::Expression),
        "pitch_bend" | "弯音" => Ok(ExpressionLaneKind::PitchBend),
        _ => Err(BridgeError::InvalidParam(format!("未知表情轨类型：{raw}"))),
    }
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.m2.expr.open" => {
            workspace.layout.select_expr_tab();
            if let Some(raw_lane) = params.get("lane").and_then(Value::as_str) {
                workspace.piano_roll_expr.active_lane = parse_expr_lane(raw_lane)?;
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m2.expr.action" => {
            workspace.layout.select_expr_tab();
            let raw_action = req_str(params, "action")?;
            let action = match raw_action {
                "scale_up" => PianoRollExprAction::ScaleSelectedValues(1.15),
                "scale_down" => PianoRollExprAction::ScaleSelectedValues(0.85),
                "apply_ramp" => PianoRollExprAction::ApplyLinearRamp,
                "apply_humanize" => PianoRollExprAction::ApplyHumanize,
                "apply_legato" => PianoRollExprAction::ApplyLegato,
                "apply_scale_snap" => PianoRollExprAction::ApplyScaleSnap,
                "toggle_scale_highlight" => PianoRollExprAction::ToggleScaleHighlight,
                "toggle_scale_snap" => PianoRollExprAction::ToggleScaleSnap,
                "cycle_scale_kind" => PianoRollExprAction::CycleScaleKind,
                "reset_lane" => PianoRollExprAction::ResetActiveLane,
                _ => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知表情轨操作：{raw_action}"
                    )));
                }
            };
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let project = bridge.active_project();
            let clip_id = project
                .tracks
                .get(&track_id)
                .and_then(|t| {
                    workspace
                        .timeline
                        .selected_clip_id
                        .filter(|cid| t.clips.contains_key(cid))
                        .or_else(|| t.clips.keys().next().copied())
                })
                .ok_or_else(|| BridgeError::InvalidParam("当前音轨无 MIDI 片段".to_string()))?;
            let _ = bridge.execute_piano_roll_expr_action(
                &mut workspace.piano_roll_expr,
                track_id,
                clip_id,
                &mut workspace.piano_roll.selected_notes,
                action,
            )?;
            if let Some(status) = workspace.piano_roll_expr.last_status.clone() {
                workspace.layout.toast_notice = Some(ToastNotice {
                    message: status,
                    detail: None,
                    is_error: false,
                });
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m2.elastic.open" => {
            workspace.layout.select_elastic_tab();
            let seed_demo = params
                .get("seed_demo_if_empty")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let has_audio_clip = bridge
                .active_project()
                .tracks
                .values()
                .any(|t| !t.audio_clips.is_empty());
            if seed_demo && !has_audio_clip {
                let track_id = resolve_target_track(bridge, workspace, params)?;
                let snap = bridge.seed_elastic_demo_clip(track_id, Actor::Agent)?;
                workspace.waveform_peaks = bridge.waveform_peaks();
                return Ok(Some(snap));
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.m2.elastic.action" => {
            workspace.layout.select_elastic_tab();
            let raw_action = req_str(params, "action")?;
            let action = match raw_action {
                "cycle_fade_curve" => TimelineElasticAction::CycleFadeCurve,
                "toggle_grid_snap" => TimelineElasticAction::ToggleGridSnap,
                "reset_selected_anchor" => TimelineElasticAction::ResetSelectedAnchor,
                "reset_all_anchors" => TimelineElasticAction::ResetAllAnchors,
                _ => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知弹性音频操作：{raw_action}"
                    )));
                }
            };
            let project = bridge.active_project();
            let target_track = resolve_target_track(bridge, workspace, params).ok();
            let active_audio = target_track
                .and_then(|tid| {
                    project
                        .tracks
                        .get(&tid)
                        .and_then(|t| t.audio_clips.values().next().map(|c| (tid, c)))
                })
                .or_else(|| {
                    project
                        .tracks
                        .iter()
                        .find_map(|(&tid, t)| t.audio_clips.values().next().map(|c| (tid, c)))
                })
                .ok_or_else(|| BridgeError::InvalidParam("当前工程无音频片段".to_string()))?;
            let model = ElasticClipOverlayModel::from_audio_clip_persisted(
                active_audio.0,
                active_audio.1,
                Vec::new(),
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let _ = bridge.execute_timeline_elastic_action(
                &mut workspace.timeline_elastic,
                &model,
                action,
                &mut workspace.invalidation,
            )?;
            let status = workspace.timeline_elastic.last_status.clone();
            if !status.is_empty() {
                workspace.layout.toast_notice = Some(ToastNotice {
                    message: status,
                    detail: None,
                    is_error: false,
                });
            }
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
