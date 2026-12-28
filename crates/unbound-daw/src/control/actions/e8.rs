use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::bus::{Actor, BusError};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{BounceInPlaceUiRequest, BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{dispatch_ws_tx, mutating_cmd, resolve_target_track};
use crate::views::WorkspaceViewState;
use crate::views::freeze_panel::{BounceInPlaceDialogProps, format_bounce_done_toast};
use crate::views::layout::ToastNotice;
use crate::views::viewmodel::WorkspaceAction;

pub fn e8_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.track.freeze",
            "冻结指定音轨为确定性只读音频缓存",
            json!({
                "type": "object",
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
        mutating_cmd(
            "daw.track.unfreeze",
            "解冻指定音轨并恢复可编辑状态",
            json!({
                "type": "object",
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
        mutating_cmd(
            "daw.track.trigger_write_guard",
            "触发冻结音轨写保护拦截并展示解冻引导横幅",
            json!({
                "type": "object",
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 }
                }
            }),
        ),
        mutating_cmd(
            "daw.track.bounce_in_place",
            "打开原地并轨弹窗或执行指定音轨的原地并轨渲染",
            json!({
                "type": "object",
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "track_index": { "type": "integer", "minimum": 0 },
                    "replace_in_place": { "type": "boolean" },
                    "tail_seconds": { "type": "number", "minimum": 0, "maximum": 10 },
                    "use_loop_range": { "type": "boolean" },
                    "normalize": { "type": "boolean" },
                    "open_dialog": { "type": "boolean" },
                    "execute": { "type": "boolean" }
                }
            }),
        ),
        mutating_cmd(
            "daw.stem.telemetry_refresh",
            "刷新分轨响度与冻结推荐列表并按需展开分轨遥测抽屉",
            json!({
                "type": "object",
                "properties": {
                    "open_drawer": { "type": "boolean" }
                }
            }),
        ),
    ]
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    current_theme: ThemeKind,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.track.freeze" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let snap = bridge
                .freeze_track(track_id)
                .map_err(BridgeError::InvalidParam)?;
            workspace
                .freeze_ui
                .last_freeze_snapshots
                .insert(track_id, snap.clone());
            workspace.timeline.selected_track_id = Some(track_id);
            if workspace.freeze_ui.write_guard_track_id == Some(track_id) {
                workspace.freeze_ui.write_guard_track_id = None;
            }
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "音轨已冻结为只读音频缓存".to_string(),
                detail: Some(format!("预计节省 {}% 算力", snap.estimated_cpu_saving_pct)),
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        "daw.track.unfreeze" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            bridge
                .unfreeze_track(track_id)
                .map_err(BridgeError::InvalidParam)?;
            workspace.freeze_ui.last_freeze_snapshots.remove(&track_id);
            if workspace.freeze_ui.write_guard_track_id == Some(track_id) {
                workspace.freeze_ui.write_guard_track_id = None;
            }
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已解冻音轨并恢复可编辑状态".to_string(),
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        "daw.track.trigger_write_guard" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            workspace.timeline.selected_track_id = Some(track_id);
            let probe = WorkspaceAction::AddMidiClip {
                track_id,
                name: "写保护探测片段".to_string(),
                start_tick: 0,
                duration_ticks: 960,
            };
            match dispatch_ws_tx(bridge, &probe) {
                Err(BridgeError::Bus(BusError::TrackFrozenWriteProtected { track_id: tid })) => {
                    workspace.freeze_ui.write_guard_track_id = Some(tid);
                    workspace.layout.toast_notice = Some(ToastNotice {
                        message: "当前音轨已冻结，请先解冻后再编辑".to_string(),
                        detail: Some("可点击上方横幅中的“立即解冻”恢复编辑".to_string()),
                        is_error: true,
                    });
                    Ok(Some(bridge.snapshot()))
                }
                Err(other) => {
                    let project = bridge.active_project();
                    if project
                        .tracks
                        .get(&track_id)
                        .is_some_and(|t| matches!(t.freeze_state, TrackFreezeState::Frozen(_)))
                    {
                        workspace.freeze_ui.write_guard_track_id = Some(track_id);
                        workspace.layout.toast_notice = Some(ToastNotice {
                            message: "当前音轨已冻结，请先解冻后再编辑".to_string(),
                            detail: None,
                            is_error: true,
                        });
                        Ok(Some(bridge.snapshot()))
                    } else {
                        Err(other)
                    }
                }
                Ok(snap) => {
                    let _ = Actor::Agent;
                    Ok(Some(snap))
                }
            }
        }
        "daw.track.bounce_in_place" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let project = bridge.active_project();
            let track_name = project
                .tracks
                .get(&track_id)
                .map(|t| t.name.as_str().to_string())
                .unwrap_or_else(|| format!("音轨 {}", track_id.get()));
            let replace_in_place = params
                .get("replace_in_place")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tail_seconds = params
                .get("tail_seconds")
                .and_then(Value::as_f64)
                .map(|v| BounceInPlaceDialogProps::clamp_tail_seconds(v as f32))
                .unwrap_or(2.0);
            let use_loop_range = params
                .get("use_loop_range")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let normalize_enabled = params
                .get("normalize")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let open_dialog = params
                .get("open_dialog")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let execute = params
                .get("execute")
                .and_then(Value::as_bool)
                .unwrap_or(!open_dialog);

            let loop_range = project
                .loop_region
                .map(|r| (r.start().get(), r.end().get()));
            let mut dialog =
                BounceInPlaceDialogProps::new(track_id, track_name.clone(), current_theme);
            dialog.replace_in_place = replace_in_place;
            dialog.tail_seconds = tail_seconds;
            dialog.loop_range_ticks = loop_range;
            dialog.use_loop_range = use_loop_range && dialog.has_valid_loop_range();
            dialog.normalize_enabled = normalize_enabled;

            if open_dialog && !execute {
                workspace.freeze_ui.bounce_dialog = Some(dialog);
                return Ok(Some(bridge.snapshot()));
            }

            let req = BounceInPlaceUiRequest {
                track_id,
                replace_in_place,
                tail_seconds,
                range_ticks: if dialog.use_loop_range {
                    loop_range
                } else {
                    None
                },
            };
            let target_track_id = bridge
                .bounce_track_in_place(req)
                .map_err(BridgeError::InvalidParam)?;
            workspace.freeze_ui.bounce_dialog = if open_dialog { Some(dialog) } else { None };
            workspace.timeline.selected_track_id = Some(target_track_id);
            let reports = bridge.analyze_track_stems_recommended();
            workspace.freeze_ui.set_stem_reports(reports);
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format_bounce_done_toast(replace_in_place).to_string(),
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        "daw.stem.telemetry_refresh" => {
            let reports = bridge.analyze_track_stems_recommended();
            let count = reports.len();
            workspace.freeze_ui.set_stem_reports(reports);
            let open_drawer = params
                .get("open_drawer")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if open_drawer {
                workspace.layout.select_stem_telemetry_tab();
            }
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("已更新 {count} 条音轨的分轨响度与冻结推荐"),
                detail: None,
                is_error: false,
            });
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
