use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_mcp::perf_export::{OfflineMixdownReport, TOOL_EXPORT_MIXDOWN};
use unbound_daw_mcp::{
    McpSessionHost, build_daw_mcp_capability_registry, build_daw_mcp_dispatcher,
    build_default_daw_mcp_dispatcher, run_stdio_dispatcher,
};
use unbound_mcp::{ERR_UNAUTHORIZED_TIER, McpCapabilityTier, McpPolicy};

fn demo_host() -> McpSessionHost {
    let project = build_demo_project().unwrap().as_ref().clone();
    McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap()
}

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn capability_registry_enforces_three_tier_risk_and_async_export_modes() {
    let registry = build_daw_mcp_capability_registry();
    let specs = registry.list();
    let readonly_count = specs
        .iter()
        .filter(|spec| spec.risk == CommandRisk::ReadOnly)
        .count();
    let mutating_count = specs
        .iter()
        .filter(|spec| spec.risk == CommandRisk::Mutating)
        .count();
    let destructive_count = specs
        .iter()
        .filter(|spec| spec.risk == CommandRisk::Destructive)
        .count();

    assert!(readonly_count >= 25);
    assert!(mutating_count >= 30);
    assert!(destructive_count >= 9);

    let stems_spec = registry.get("daw.export_stems_delivery").unwrap();
    assert_eq!(stems_spec.execution_mode, CapabilityExecutionMode::AsyncJob);
    assert_eq!(stems_spec.mcp_tool_name(), "daw_export_stems_delivery");

    let mixdown_spec = registry.get("daw.export_mixdown").unwrap();
    assert_eq!(
        mixdown_spec.execution_mode,
        CapabilityExecutionMode::AsyncJob
    );
    assert_eq!(mixdown_spec.mcp_tool_name(), "daw_export_mixdown");

    let remove_spec = registry.get("daw.remove_track").unwrap();
    assert_eq!(remove_spec.risk, CommandRisk::Destructive);

    assert!(registry.get("job.status").is_some());
    assert!(registry.get("job.cancel").is_some());
    assert!(registry.get("job.list").is_some());
}

#[test]
fn upstream_mcp_dispatcher_enforces_policy_tiers_and_dot_to_underscore_mapping() {
    let host = Arc::new(Mutex::new(demo_host()));
    let readonly_dispatcher = build_default_daw_mcp_dispatcher(Arc::clone(&host));

    let list_resp = readonly_dispatcher
        .handle_value(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list"
        }))
        .unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "daw_list_tracks"));
    assert!(!tools.iter().any(|t| t["name"] == "daw_remove_track"));
    assert!(!tools.iter().any(|t| t["name"] == "daw_upsert_track"));

    let dot_call_resp = readonly_dispatcher
        .handle_value(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "daw.list_tracks",
                "arguments": {}
            }
        }))
        .unwrap();
    assert!(dot_call_resp["error"].is_null());

    let denied_write = readonly_dispatcher
        .handle_value(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "daw_upsert_track",
                "arguments": { "name": "Blocked" }
            }
        }))
        .unwrap();
    assert_eq!(denied_write["error"]["code"], ERR_UNAUTHORIZED_TIER);

    let write_dispatcher = build_daw_mcp_dispatcher(
        Arc::clone(&host),
        McpPolicy::allow_only([McpCapabilityTier::ReadOnly, McpCapabilityTier::Write]),
    );
    let denied_admin = write_dispatcher
        .handle_value(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "daw_remove_track",
                "arguments": { "track_id": 1 }
            }
        }))
        .unwrap();
    assert_eq!(denied_admin["error"]["code"], ERR_UNAUTHORIZED_TIER);

    let stdio_input = format!(
        "{}\n",
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "daw_get_project_snapshot", "arguments": {} }
        })
    );
    let mut stdio_output = Vec::new();
    run_stdio_dispatcher(
        &readonly_dispatcher,
        Cursor::new(stdio_input.as_bytes()),
        &mut stdio_output,
    )
    .unwrap();
    let resp: Value = serde_json::from_slice(&stdio_output).unwrap();
    assert_eq!(resp["id"], 5);
    assert!(resp["error"].is_null());
}

#[test]
fn offline_mixdown_async_job_reports_progress_and_supports_cancel() {
    let mut host = demo_host();
    let out_dir = unique_temp_dir("m3_1_mixdown_job");
    let out_path = out_dir.join("mixdown.wav");

    let handle = host
        .call_tool(
            TOOL_EXPORT_MIXDOWN,
            json!({
                "output_path": out_path.to_string_lossy(),
                "sample_rate_hz": 48000,
                "duration_secs": 0.1,
                "seed": 7
            }),
        )
        .unwrap();
    let job_id = handle["jobId"].as_str().unwrap().to_string();

    let mut final_status = Value::Null;
    for _ in 0..200 {
        let status = host
            .call_tool("job.status", json!({ "jobId": job_id }))
            .unwrap();
        let state = status["state"].as_str().unwrap_or_default();
        if matches!(state, "succeeded" | "failed" | "cancelled") {
            final_status = status;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(final_status["state"].as_str(), Some("succeeded"));
    let report: OfflineMixdownReport =
        serde_json::from_value(final_status["result"].clone()).unwrap();
    assert!(PathBuf::from(&report.output_path).exists());
    assert!(report.mixdown.byte_len > 44);

    let cancel_path = out_dir.join("cancel_mixdown.wav");
    let cancel_handle = host
        .call_tool(
            "daw.export_mixdown",
            json!({
                "output_path": cancel_path.to_string_lossy(),
                "sample_rate_hz": 48000,
                "duration_secs": 4.0,
                "seed": 9
            }),
        )
        .unwrap();
    let cancel_job_id = cancel_handle["jobId"].as_str().unwrap().to_string();
    let _ = host
        .call_tool("job.cancel", json!({ "jobId": cancel_job_id }))
        .unwrap();
    let listed = host.call_tool("job.list", json!({})).unwrap();
    assert!(listed["jobs"].as_array().is_some_and(|arr| arr.len() >= 2));

    let _ = fs::remove_dir_all(&out_dir);
}
