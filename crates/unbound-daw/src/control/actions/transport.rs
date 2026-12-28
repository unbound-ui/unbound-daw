use std::path::Path;

use serde_json::Value;
use unbound_daw_core::bus::Actor;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, ExportState, UiEngineBridge, UiEngineCommand, format_export_toast_detail,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, parse_theme_value};
use crate::control::actions::{ControlActionResult, dispatch_ws_tx, req_f64, req_str, req_u64};
use crate::control::parse_drawer_tab;
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;
use crate::views::viewmodel::WorkspaceAction;

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<ControlActionResult>, BridgeError> {
    let mut theme = current_theme;
    let snapshot = match name {
        "daw.transport.play" => bridge.dispatch(UiEngineCommand::Play)?,
        "daw.transport.stop" => bridge.dispatch(UiEngineCommand::Stop)?,
        "daw.transport.seek" => {
            bridge.dispatch(UiEngineCommand::SeekTick(req_u64(params, "tick")?))?
        }
        "daw.transport.loop" => {
            if let Some(enabled) = params.get("enabled").and_then(Value::as_bool) {
                bridge.dispatch(UiEngineCommand::SetLoop(enabled))?
            } else {
                bridge.dispatch(UiEngineCommand::ToggleLoop)?
            }
        }
        "daw.transport.loop_region" => {
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let start_tick = params.get("start_tick").and_then(Value::as_u64);
            let end_tick = params.get("end_tick").and_then(Value::as_u64);
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::SetLoopRegion {
                    enabled,
                    start_tick,
                    end_tick,
                },
            )?
        }
        "daw.transport.bpm" => {
            let bpm_milli = (req_f64(params, "bpm")? * 1_000.0).round() as u32;
            bridge.dispatch(UiEngineCommand::SetBpmMilli {
                bpm_milli,
                actor: Actor::Agent,
            })?
        }
        "daw.drawer.tab" => {
            let tab_raw = req_str(params, "tab")?;
            if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "sound_match" | "audio_to_patch" | "音色匹配"
            ) {
                workspace.layout.select_sound_match_tab();
            } else if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "automix" | "auto_mix" | "智能混音"
            ) {
                workspace.layout.select_automix_tab();
            } else if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "stem_telemetry" | "stem" | "分轨遥测"
            ) {
                workspace.layout.select_stem_telemetry_tab();
                if workspace.freeze_ui.stem_reports.is_empty() {
                    let reports = bridge.analyze_track_stems_recommended();
                    workspace.freeze_ui.set_stem_reports(reports);
                }
            } else if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "midi_expr" | "expr" | "表达轨"
            ) {
                workspace.layout.select_expr_tab();
            } else if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "timeline_elastic" | "elastic" | "弹性音频"
            ) {
                workspace.layout.select_elastic_tab();
            } else {
                let tab = parse_drawer_tab(tab_raw)
                    .ok_or_else(|| BridgeError::InvalidParam(format!("未知抽屉页签：{tab_raw}")))?;
                workspace.layout.select_bottom_tab(tab);
            }
            bridge.snapshot()
        }
        "daw.drawer.toggle" => {
            workspace.layout.toggle_bottom_drawer();
            bridge.snapshot()
        }
        "daw.drawer.height" => {
            let height_px = req_f64(params, "height_px")? as f32;
            workspace.layout.resize_bottom_drawer(height_px);
            bridge.snapshot()
        }
        "daw.live.note_on" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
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
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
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
            let snap = bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: default_export_dir.to_path_buf(),
                file_name,
            })?;
            if let ExportState::Completed { path, bytes } = &snap.export_state {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(DEFAULT_EXPORT_FILE_NAME);
                let detailed = bridge.last_detailed_export_report();
                workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("导出完成：{name}"),
                    detail: Some(format_export_toast_detail(*bytes, detailed.as_ref())),
                    is_error: false,
                });
            }
            snap
        }
        "daw.theme.set" => {
            let raw = req_str(params, "theme")?;
            theme =
                parse_theme_value(raw).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            bridge.snapshot()
        }
        _ => return Ok(None),
    };
    Ok(Some(ControlActionResult { snapshot, theme }))
}
