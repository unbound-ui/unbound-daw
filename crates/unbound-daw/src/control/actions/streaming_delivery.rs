use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::streaming_delivery::{
    execute_streaming_delivery_export_from_bridge, sync_streaming_delivery_stems_from_bridge,
};
use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{mutating_cmd, readonly_cmd};
use crate::views::WorkspaceViewState;
use crate::views::streaming_delivery::{
    DitherModeOption, StemExportScopeOption, StreamingDeliveryAction, StreamingDeliveryEvent,
    StreamingFormatOption, StreamingPresetOption,
};

fn strict_empty_schema() -> Value {
    json!({ "type": "object", "additionalProperties": false, "properties": {} })
}

fn configure_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "preset": { "type": "string" },
            "target_lufs": { "type": "number" },
            "ceiling_dbtp": { "type": "number" },
            "format": { "type": "string" },
            "dither": { "type": "string" },
            "enable_true_peak_limiter": { "type": "boolean" },
            "scope": { "type": "string" },
            "output_title": { "type": "string" },
            "write_certificates": { "type": "boolean" }
        }
    })
}

fn export_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "preset": { "type": "string" },
            "target_lufs": { "type": "number" },
            "ceiling_dbtp": { "type": "number" },
            "format": { "type": "string" },
            "dither": { "type": "string" },
            "enable_true_peak_limiter": { "type": "boolean" },
            "scope": { "type": "string" },
            "output_title": { "type": "string" },
            "write_certificates": { "type": "boolean" },
            "output_dir": { "type": "string" }
        }
    })
}

pub fn streaming_delivery_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.delivery.open",
            "打开商业流媒体成品交付向导并同步分轨列表",
            strict_empty_schema(),
        ),
        mutating_cmd(
            "daw.delivery.close",
            "关闭商业流媒体成品交付向导",
            strict_empty_schema(),
        ),
        mutating_cmd(
            "daw.delivery.configure",
            "配置流媒体交付向导的平台响度预设、格式、抖动、真峰值限幅器与分轨范围",
            configure_schema(),
        ),
        mutating_cmd(
            "daw.delivery.run",
            "执行商业级流媒体成品与全分轨包异步导出并生成合规证书与 SHA-256 清单",
            export_schema(),
        ),
        readonly_cmd(
            "daw.delivery.report_get",
            "读取最近一次流媒体成品交付合规证书与导出状态",
            strict_empty_schema(),
        ),
        readonly_cmd(
            "daw.m8.delivery.sync_stems",
            "同步当前工程的全部可导出分轨至流媒体交付向导",
            strict_empty_schema(),
        ),
        mutating_cmd(
            "daw.m8.delivery.configure",
            "配置商业流媒体交付向导的平台响度预设、格式、抖动、真峰值限幅器与分轨范围",
            configure_schema(),
        ),
        mutating_cmd(
            "daw.m8.delivery.export",
            "执行商业级流媒体成品与全分轨包导出并生成 JSON/Markdown 合规证书与 SHA-256 清单",
            export_schema(),
        ),
    ]
}

fn parse_preset(raw: &str) -> Result<StreamingPresetOption, BridgeError> {
    match raw {
        "spotify" => Ok(StreamingPresetOption::SpotifyStandard),
        "apple_music" => Ok(StreamingPresetOption::AppleMusicStandard),
        "club" => Ok(StreamingPresetOption::ClubHighLoudness),
        "custom" => Ok(StreamingPresetOption::Custom),
        _ => Err(BridgeError::InvalidParam(format!(
            "不支持的流媒体预设：{raw}"
        ))),
    }
}

fn parse_format(raw: &str) -> Result<StreamingFormatOption, BridgeError> {
    match raw {
        "wav16" => Ok(StreamingFormatOption::Wav16),
        "wav24" => Ok(StreamingFormatOption::Wav24),
        "wav32f" => Ok(StreamingFormatOption::Wav32f),
        "flac16" => Ok(StreamingFormatOption::Flac16),
        "flac24" => Ok(StreamingFormatOption::Flac24),
        "ogg" | "ogg_vorbis" => Ok(StreamingFormatOption::OggVorbis),
        "mp3" => Ok(StreamingFormatOption::Mp3),
        _ => Err(BridgeError::InvalidParam(format!(
            "不支持的导出格式：{raw}"
        ))),
    }
}

fn parse_dither(raw: &str) -> Result<DitherModeOption, BridgeError> {
    match raw {
        "off" => Ok(DitherModeOption::Off),
        "tpdf" => Ok(DitherModeOption::Tpdf),
        "tpdf_noise_shaped" => Ok(DitherModeOption::TpdfNoiseShaped),
        _ => Err(BridgeError::InvalidParam(format!(
            "不支持的抖动模式：{raw}"
        ))),
    }
}

fn parse_scope(raw: &str) -> Result<StemExportScopeOption, BridgeError> {
    match raw {
        "master_only" => Ok(StemExportScopeOption::MasterOnly),
        "selected_stems" => Ok(StemExportScopeOption::SelectedStems),
        "all_stems_and_master" => Ok(StemExportScopeOption::AllStemsAndMaster),
        _ => Err(BridgeError::InvalidParam(format!(
            "不支持的分轨范围：{raw}"
        ))),
    }
}

fn apply_delivery_params(
    workspace: &mut WorkspaceViewState,
    params: &Value,
) -> Result<(), BridgeError> {
    let wizard = &mut workspace.streaming_delivery;
    if let Some(raw) = params.get("preset").and_then(Value::as_str) {
        let preset = parse_preset(raw)?;
        wizard
            .apply_action(StreamingDeliveryAction::SelectPreset(preset))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(lufs) = params.get("target_lufs").and_then(Value::as_f64) {
        wizard
            .apply_action(StreamingDeliveryAction::SetTargetLufs(lufs))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(ceiling) = params.get("ceiling_dbtp").and_then(Value::as_f64) {
        wizard
            .apply_action(StreamingDeliveryAction::SetTruePeakCeiling(ceiling))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(raw) = params.get("format").and_then(Value::as_str) {
        let fmt = parse_format(raw)?;
        wizard
            .apply_action(StreamingDeliveryAction::SelectFormat(fmt))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(raw) = params.get("dither").and_then(Value::as_str) {
        let dither = parse_dither(raw)?;
        wizard
            .apply_action(StreamingDeliveryAction::SelectDitherMode(dither))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(enabled) = params
        .get("enable_true_peak_limiter")
        .and_then(Value::as_bool)
        && wizard.config.enable_true_peak_limiter != enabled
    {
        wizard
            .apply_action(StreamingDeliveryAction::ToggleTruePeakLimiter)
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(raw) = params.get("scope").and_then(Value::as_str) {
        let scope = parse_scope(raw)?;
        wizard
            .apply_action(StreamingDeliveryAction::SelectScope(scope))
            .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
    }
    if let Some(title) = params.get("output_title").and_then(Value::as_str) {
        wizard.config.output_title = title.to_string();
        wizard.revision = wizard.revision.wrapping_add(1);
    }
    if let Some(write_cert) = params.get("write_certificates").and_then(Value::as_bool) {
        wizard.config.write_certificates = write_cert;
        wizard.revision = wizard.revision.wrapping_add(1);
    }
    Ok(())
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.delivery.open" => {
            sync_streaming_delivery_stems_from_bridge(bridge, &mut workspace.streaming_delivery);
            workspace.layout.open_streaming_delivery();
            Ok(Some(bridge.snapshot()))
        }
        "daw.delivery.close" => {
            workspace.layout.streaming_delivery_open = false;
            Ok(Some(bridge.snapshot()))
        }
        "daw.delivery.report_get" | "daw.m8.delivery.sync_stems" => {
            sync_streaming_delivery_stems_from_bridge(bridge, &mut workspace.streaming_delivery);
            Ok(Some(bridge.snapshot()))
        }
        "daw.delivery.configure" | "daw.m8.delivery.configure" => {
            apply_delivery_params(workspace, params)?;
            Ok(Some(bridge.snapshot()))
        }
        "daw.delivery.run" | "daw.m8.delivery.export" => {
            if workspace.streaming_delivery.stems.is_empty() {
                sync_streaming_delivery_stems_from_bridge(
                    bridge,
                    &mut workspace.streaming_delivery,
                );
            }
            apply_delivery_params(workspace, params)?;
            workspace
                .streaming_delivery
                .apply_action(StreamingDeliveryAction::StartExport)
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            let events = workspace.streaming_delivery.drain_events();
            let request = events
                .into_iter()
                .find_map(|ev| match ev {
                    StreamingDeliveryEvent::ExportRequested(req) => Some(req),
                    StreamingDeliveryEvent::ExportCancelled => None,
                })
                .ok_or_else(|| BridgeError::InvalidParam("未生成流媒体导出请求".to_string()))?;
            let target_dir = params
                .get("output_dir")
                .and_then(Value::as_str)
                .map(PathBuf::from)
                .unwrap_or_else(|| default_export_dir.to_path_buf());
            let _ = execute_streaming_delivery_export_from_bridge(
                bridge,
                &target_dir,
                &mut workspace.streaming_delivery,
                &request,
            )?;
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
