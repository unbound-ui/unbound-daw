use std::io::Cursor;

use serde_json::{Value, json};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_dsp::{DspNodeRegistry, NODE_KIND_FX_SVF_FILTER, build_demo_project};
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, JSONRPC_INVALID_PARAMS, McpSessionHost,
    RESOURCE_PREVIEW_DIFF_OVERLAY, TargetAcousticFeatures, extract_param_space, run_stdio_loop,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn find_filter_node(host: &McpSessionHost) -> (TrackId, PatchNodeId) {
    let snap = host.bus().snapshot();
    for track in snap.tracks.values() {
        for node in track.patch.nodes.values() {
            if node.kind.as_str() == NODE_KIND_FX_SVF_FILTER {
                return (track.id, node.id);
            }
        }
    }
    panic!("demo project must contain an fx.svf_filter node");
}

fn send_stdio_request(host: &mut McpSessionHost, payload: Value) -> Value {
    let line = format!("{payload}\n");
    let mut output = Vec::new();
    let processed = run_stdio_loop(host, Cursor::new(line.as_bytes()), &mut output).unwrap();
    assert_eq!(processed, 1);
    let text = std::str::from_utf8(&output).unwrap().trim();
    serde_json::from_str(text).unwrap()
}

#[test]
fn param_space_extraction_and_config_validation_work_from_registry() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);
    let registry = DspNodeRegistry::new();

    let params = extract_param_space(
        &host.bus().snapshot(),
        track_id,
        Some(&[filter_node_id]),
        None,
        &registry,
    )
    .unwrap();
    assert!(!params.is_empty());
    assert!(params.iter().any(|p| p.key.as_str() == "cutoff_hz"));

    let unknown_field_err = host
        .call_tool(
            "daw_auto_patch_optimize",
            json!({
                "track_id": track_id.get(),
                "start_tick": 0,
                "end_tick": 1920,
                "target_features": {
                    "integrated_lufs": -14.0,
                    "bogus_field": 1.0
                }
            }),
        )
        .unwrap_err();
    assert_eq!(unknown_field_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let empty_target_err = host
        .call_tool(
            "daw_auto_patch_optimize",
            json!({
                "track_id": track_id.get(),
                "start_tick": 0,
                "end_tick": 1920,
                "target_features": {}
            }),
        )
        .unwrap_err();
    assert_eq!(empty_target_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let over_budget_err = host
        .call_tool(
            "daw_auto_patch_optimize",
            json!({
                "track_id": track_id.get(),
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 256,
                "target_features": {
                    "integrated_lufs": -14.0
                }
            }),
        )
        .unwrap_err();
    assert_eq!(over_budget_err.rpc_code(), JSONRPC_INVALID_PARAMS);
}

#[test]
fn identical_seeds_produce_byte_identical_optimization_results() {
    let mut host_a = demo_host();
    let mut host_b = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host_a);

    let args = json!({
        "track_id": track_id.get(),
        "node_ids": [filter_node_id.get()],
        "param_keys": ["cutoff_hz"],
        "target_features": {
            "spectral_centroid_hz": 1100.0,
            "band_energies": {
                "low_dbfs": -18.0,
                "mid_dbfs": -20.0,
                "high_dbfs": -24.0
            }
        },
        "sample_rate_hz": 48000,
        "render_seed": 1337,
        "optimizer_seed": 2026,
        "start_tick": 0,
        "end_tick": 1920,
        "max_iterations": 8,
        "patience": 4,
        "apply_mode": "dry_run",
        "rollback_on_non_convergence": false,
        "policy": {
            "profile": "custom",
            "min_rms_dbfs": -60.0,
            "max_true_peak_dbtp": 1.0
        }
    });

    let res_a = host_a
        .call_tool("daw_auto_patch_optimize", args.clone())
        .unwrap();
    let res_b = host_b.call_tool("daw_auto_patch_optimize", args).unwrap();

    assert_eq!(
        serde_json::to_string(&res_a["optimized_params"]).unwrap(),
        serde_json::to_string(&res_b["optimized_params"]).unwrap()
    );
    assert_eq!(
        serde_json::to_string(&res_a["trace"]).unwrap(),
        serde_json::to_string(&res_b["trace"]).unwrap()
    );
    assert_eq!(res_a["best_distance"], res_b["best_distance"]);
}

#[test]
fn optimizer_converges_monotonically_and_lands_in_preview_with_diff_overlay() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    host.call_tool(
        "daw_set_track_mix",
        json!({
            "track_id": track_id.get(),
            "solo": true
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_patch_param",
        json!({
            "track_id": track_id.get(),
            "node_id": filter_node_id.get(),
            "key": "cutoff_hz",
            "value": { "type": "float", "value": 900.0 }
        }),
    )
    .unwrap();

    let ref_telemetry = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 77,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();

    let ref_report = serde_json::from_value(ref_telemetry["report"].clone()).unwrap();
    let target_features = TargetAcousticFeatures::from_report(&ref_report);

    host.call_tool(
        "daw_set_patch_param",
        json!({
            "track_id": track_id.get(),
            "node_id": filter_node_id.get(),
            "key": "cutoff_hz",
            "value": { "type": "float", "value": 10000.0 }
        }),
    )
    .unwrap();

    let rev_before = host.bus().revision();

    let resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "opt-1",
            "method": "tools/call",
            "params": {
                "name": "daw_auto_patch_optimize",
                "arguments": {
                    "track_id": track_id.get(),
                    "node_ids": [filter_node_id.get()],
                    "param_keys": ["cutoff_hz"],
                    "target_features": target_features,
                    "sample_rate_hz": 48000,
                    "render_seed": 77,
                    "optimizer_seed": 42,
                    "start_tick": 0,
                    "end_tick": 1920,
                    "max_iterations": 12,
                    "target_distance_threshold": 0.25,
                    "patience": 6,
                    "apply_mode": "preview",
                    "rollback_on_non_convergence": false,
                    "policy": {
                        "profile": "custom",
                        "min_rms_dbfs": -60.0,
                        "max_true_peak_dbtp": 1.0
                    }
                }
            }
        }),
    );

    assert!(resp["error"].is_null(), "unexpected error: {resp}");
    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    let result: Value = serde_json::from_str(text).unwrap();

    assert_eq!(result["rolled_back"], false);
    let baseline_dist = result["baseline_distance"].as_f64().unwrap();
    let best_dist = result["best_distance"].as_f64().unwrap();
    assert!(
        best_dist < baseline_dist,
        "expected distance reduction: baseline={baseline_dist}, best={best_dist}"
    );

    let trace = result["trace"].as_array().unwrap();
    assert!(!trace.is_empty());
    let mut prev_best = f64::INFINITY;
    for entry in trace {
        let b = entry["best_distance_so_far"].as_f64().unwrap();
        assert!(b <= prev_best + 1e-12);
        prev_best = b;
        if entry["accepted"].as_bool().unwrap() {
            assert_ne!(entry["gate_status"], "fail");
        }
    }

    assert_eq!(host.bus().revision(), rev_before);
    let overlay_res = host.read_resource(RESOURCE_PREVIEW_DIFF_OVERLAY).unwrap();
    assert_eq!(overlay_res["active"], true);
    assert!(
        !overlay_res["overlay"]["param_overlays"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn non_converged_or_over_budget_optimization_rolls_back_with_zero_pollution() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let rev_before = host.bus().revision();
    let next_id_before = host.bus().snapshot().id_allocator.peek_next();
    let undo_before = host.bus().undo_depth();

    let res = host
        .call_tool(
            "daw_auto_patch_optimize",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "target_features": {
                    "spectral_centroid_hz": 19900.0,
                    "integrated_lufs": -0.1,
                    "band_energies": {
                        "low_dbfs": 0.0,
                        "mid_dbfs": 0.0,
                        "high_dbfs": 0.0
                    }
                },
                "sample_rate_hz": 48000,
                "render_seed": 5,
                "optimizer_seed": 9,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 4,
                "target_distance_threshold": 0.0001,
                "patience": 4,
                "apply_mode": "preview",
                "rollback_on_non_convergence": true,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();

    assert_eq!(res["status"], "rolled_back");
    assert_eq!(res["rolled_back"], true);
    assert!(res["diff_overlay"].is_null());

    assert_eq!(host.bus().revision(), rev_before);
    assert_eq!(
        host.bus().snapshot().id_allocator.peek_next(),
        next_id_before
    );
    assert_eq!(host.bus().undo_depth(), undo_before);
    let overlay_res = host.read_resource(RESOURCE_PREVIEW_DIFF_OVERLAY).unwrap();
    assert_eq!(overlay_res["active"], false);
}

#[test]
fn stale_expected_revision_on_auto_patch_optimize_returns_conflict() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "opt-conflict",
            "method": "tools/call",
            "params": {
                "name": "daw_auto_patch_optimize",
                "arguments": {
                    "track_id": track_id.get(),
                    "node_ids": [filter_node_id.get()],
                    "target_features": {
                        "integrated_lufs": -14.0
                    },
                    "start_tick": 0,
                    "end_tick": 1920,
                    "expected_revision": 99
                }
            }
        }),
    );

    assert_eq!(resp["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert_eq!(resp["error"]["data"]["conflict"]["expected_revision"], 99);
    assert_eq!(resp["error"]["data"]["conflict"]["actual_revision"], 0);
}
