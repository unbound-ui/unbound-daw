use std::path::Path;

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{empty_schema, mutating_cmd};
use crate::views::WorkspaceViewState;
use crate::views::perf_export_hud::{ExportAudioFormat, ExportScope, LoudnessTarget};

pub fn m4_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.m4.perf_hud.open",
            "打开 M4 性能监视 HUD 与成品导出向导面板",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.m4.perf_hud.sample",
            "采样实时音频回调预算并刷新 HUD 遥测",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.m4.perf_hud.reset_xrun",
            "重置实时音频过载 XRUN 计数",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.m4.perf_hud.bench",
            "运行确定性多轨性能压测基准",
            json!({
                "type": "object",
                "properties": {
                    "block_count": { "type": "integer", "minimum": 1, "maximum": 16 }
                }
            }),
        ),
        mutating_cmd(
            "daw.m4.export.run",
            "执行 WAV/FLAC 母带与分轨导出并更新响度审计摘要",
            json!({
                "type": "object",
                "properties": {
                    "format": { "type": "string" },
                    "scope": { "type": "string" },
                    "loudness": { "type": "string" },
                    "output_title": { "type": "string" }
                }
            }),
        ),
        mutating_cmd(
            "daw.m4.snapshot.save",
            "保存大工程增量压缩快照",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.m4.snapshot.recover",
            "从最近健康增量快照执行崩溃恢复校验",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.m4.mcp.dispatch",
            "通过主壳路由调用指定 MCP 工具",
            json!({
                "type": "object",
                "required": ["tool"],
                "properties": {
                    "tool": { "type": "string" },
                    "arguments": { "type": "object" }
                }
            }),
        ),
    ]
}

fn parse_format(raw: Option<&str>) -> ExportAudioFormat {
    match raw {
        Some("wav16") => ExportAudioFormat::Wav16Bit,
        Some("wav32f") => ExportAudioFormat::Wav32BitFloat,
        Some("flac16") => ExportAudioFormat::Flac16Bit,
        Some("flac24") => ExportAudioFormat::Flac24Bit,
        _ => ExportAudioFormat::Wav24Bit,
    }
}

fn parse_scope(raw: Option<&str>) -> ExportScope {
    match raw {
        Some("selected_stems") => ExportScope::SelectedStems,
        Some("all_stems_and_master") => ExportScope::AllStemsAndMaster,
        _ => ExportScope::MasterMix,
    }
}

fn parse_loudness(raw: Option<&str>) -> LoudnessTarget {
    match raw {
        Some("release_minus9") => LoudnessTarget::ReleaseMinus9,
        Some("original") => LoudnessTarget::OriginalDynamics,
        _ => LoudnessTarget::StreamingMinus14,
    }
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.m4.perf_hud.open" => {
            workspace.layout.select_perf_export_tab();
            bridge.m4_sample_telemetry(&mut workspace.perf_export_hud);
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.perf_hud.sample" => {
            bridge.m4_sample_telemetry(&mut workspace.perf_export_hud);
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.perf_hud.reset_xrun" => {
            bridge.m4_reset_xrun_counter(&mut workspace.perf_export_hud);
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.perf_hud.bench" => {
            let block_count = params
                .get("block_count")
                .and_then(Value::as_u64)
                .unwrap_or(4) as usize;
            let _ = bridge.m4_run_perf_bench(&mut workspace.perf_export_hud, block_count)?;
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.export.run" => {
            workspace.perf_export_hud.export_config.format =
                parse_format(params.get("format").and_then(Value::as_str));
            workspace.perf_export_hud.export_config.scope =
                parse_scope(params.get("scope").and_then(Value::as_str));
            workspace.perf_export_hud.export_config.loudness_target =
                parse_loudness(params.get("loudness").and_then(Value::as_str));
            if let Some(title) = params.get("output_title").and_then(Value::as_str) {
                workspace.perf_export_hud.export_config.output_title = title.to_string();
            }
            let req = workspace
                .perf_export_hud
                .validate_export_config()
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            let _ = bridge.m4_execute_delivery_export(
                default_export_dir,
                &mut workspace.perf_export_hud,
                &req,
            )?;
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.snapshot.save" => {
            let _ = bridge.m4_create_snapshot(&mut workspace.perf_export_hud)?;
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.snapshot.recover" => {
            let _ = bridge.m4_recover_snapshot(&mut workspace.perf_export_hud)?;
            Ok(Some(bridge.snapshot()))
        }
        "daw.m4.mcp.dispatch" => {
            let tool = params
                .get("tool")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 tool 名称".to_string()))?;
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let _ = bridge.m4_dispatch_mcp_tool(tool, arguments)?;
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
