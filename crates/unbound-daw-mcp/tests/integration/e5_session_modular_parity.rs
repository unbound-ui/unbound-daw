use std::io::Cursor;

use serde_json::{Value, json};
use unbound_daw_core::audio_to_patch::{AudioToPatchSessionSnapshot, AudioToPatchStage};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_dsp::{NODE_KIND_FX_SVF_FILTER, build_demo_project};
use unbound_daw_mcp::{
    ERR_PREVIEW_SESSION_CONFLICT, McpSessionHost, RESOURCE_AUDIO_TO_PATCH_SESSION,
    TargetAcousticFeatures, run_stdio_loop,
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
fn modular_session_split_preserves_byte_identical_snapshots_and_preview_parity() {
    let mut host_a = demo_host();
    let mut host_b = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host_a);

    let target = TargetAcousticFeatures {
        spectral_centroid_hz: Some(1550.0),
        ..Default::default()
    };

    let make_start_args = |run_immediately: bool| {
        json!({
            "track_id": track_id.get(),
            "node_ids": [filter_node_id.get()],
            "param_keys": ["cutoff_hz"],
            "target_features": target,
            "sample_rate_hz": 48000,
            "render_seed": 2026,
            "optimizer_seed": 9999,
            "start_tick": 0,
            "end_tick": 1920,
            "max_iterations": 6,
            "rollback_on_non_convergence": false,
            "run_immediately": run_immediately,
            "policy": {
                "profile": "custom",
                "min_rms_dbfs": -60.0,
                "max_true_peak_dbtp": 1.0
            }
        })
    };

    let snap_a_val = host_a
        .call_tool("daw_audio_to_patch_start", make_start_args(true))
        .unwrap();
    let mut snap_b_val = host_b
        .call_tool("daw_audio_to_patch_start", make_start_args(false))
        .unwrap();
    while snap_b_val["stage"] == "optimizing" {
        snap_b_val = host_b
            .call_tool("daw_audio_to_patch_step", json!({ "max_steps": 2 }))
            .unwrap();
    }

    let snap_a: AudioToPatchSessionSnapshot = serde_json::from_value(snap_a_val).unwrap();
    let snap_b: AudioToPatchSessionSnapshot = serde_json::from_value(snap_b_val).unwrap();
    assert_eq!(snap_a.stage, AudioToPatchStage::ReadyForReview);
    assert_eq!(snap_b.stage, AudioToPatchStage::ReadyForReview);
    assert_eq!(
        serde_json::to_string(&snap_a).unwrap(),
        serde_json::to_string(&snap_b).unwrap()
    );

    let res_resp = send_stdio_request(
        &mut host_a,
        json!({
            "jsonrpc": "2.0",
            "id": "mod-parity-res",
            "method": "resources/read",
            "params": { "uri": RESOURCE_AUDIO_TO_PATCH_SESSION }
        }),
    );
    assert!(res_resp["error"].is_null());
    let text = res_resp["result"]["contents"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed["available"], true);
    assert_eq!(parsed["session"]["session_id"], snap_a.session_id.get());
    assert_eq!(parsed["session"]["stage"], "ready_for_review");
    assert_eq!(
        parsed["session"]["progress"]["completed_iterations"],
        snap_a.progress.completed_iterations
    );
    assert_eq!(
        parsed["session"]["candidates"].as_array().unwrap().len(),
        snap_a.candidates.len()
    );

    let prev_orig = host_a
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap_a.session_id.get(),
                "preview_mode": "original_patch",
                "candidate_index": 0
            }),
        )
        .unwrap();
    assert_eq!(prev_orig["snapshot"]["stage"], "previewing_candidate");

    let prev_cand = host_a
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap_a.session_id.get(),
                "preview_mode": "candidate_patch",
                "candidate_index": 0
            }),
        )
        .unwrap();
    assert_eq!(prev_cand["snapshot"]["preview_mode"], "candidate_patch");

    let conflict = host_a
        .call_tool(
            "daw_preview_begin",
            json!({
                "label": "Blocked preview",
                "commands": [{ "type": "rename_project", "name": "Blocked" }]
            }),
        )
        .unwrap_err();
    assert_eq!(conflict.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    let rolled = host_a
        .call_tool(
            "daw_audio_to_patch_rollback",
            json!({ "session_id": snap_a.session_id.get() }),
        )
        .unwrap();
    assert_eq!(rolled["snapshot"]["stage"], "rolled_back");
    assert!(host_a.active_preview().is_none());
}
