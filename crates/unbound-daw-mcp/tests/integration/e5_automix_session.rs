use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use serde_json::{Value, json};
use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_PREVIEW_SESSION_CONFLICT, McpSessionHost,
    RESOURCE_AUDIO_TO_PATCH_SESSION, RESOURCE_AUTOMIX_SESSION, all_resource_descriptors,
    all_tool_descriptors, run_stdio_loop,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn send_stdio_request(host: &mut McpSessionHost, payload: Value) -> Value {
    let line = format!("{payload}\n");
    let mut output = Vec::new();
    let processed = run_stdio_loop(host, Cursor::new(line.as_bytes()), &mut output).unwrap();
    assert_eq!(processed, 1);
    let text = std::str::from_utf8(&output).unwrap().trim();
    serde_json::from_str(text).unwrap()
}

fn demo_track_ids(host: &McpSessionHost) -> Vec<TrackId> {
    host.bus().snapshot().tracks.keys().copied().collect()
}

fn topology_signature(
    project: &Project,
) -> (
    BTreeMap<TrackId, BTreeSet<PatchNodeId>>,
    BTreeSet<PatchNodeId>,
) {
    let track_nodes = project
        .tracks
        .iter()
        .map(|(tid, track)| (*tid, track.patch.nodes.keys().copied().collect()))
        .collect();
    let master_nodes = project
        .master_fx
        .as_ref()
        .map(|fx| fx.nodes.keys().copied().collect())
        .unwrap_or_default();
    (track_nodes, master_nodes)
}

fn hot_demo_host() -> (McpSessionHost, Vec<TrackId>) {
    let mut host = demo_host();
    let tracks = demo_track_ids(&host);
    for &tid in tracks.iter().take(4) {
        host.call_tool(
            "daw_set_track_mix",
            json!({ "track_id": tid.get(), "gain_db": 5.5 }),
        )
        .unwrap();
    }
    (host, tracks)
}

#[test]
fn automix_immediate_and_stepped_reproducibility_is_byte_identical() {
    let (mut host_a, tracks_a) = hot_demo_host();
    let (mut host_b, _) = hot_demo_host();

    let mut roles = serde_json::Map::new();
    if let Some(t0) = tracks_a.first() {
        roles.insert(t0.get().to_string(), json!("drums"));
    }
    if let Some(t1) = tracks_a.get(1) {
        roles.insert(t1.get().to_string(), json!("bass"));
    }
    if let Some(t2) = tracks_a.get(2) {
        roles.insert(t2.get().to_string(), json!("lead"));
    }
    if let Some(t3) = tracks_a.get(3) {
        roles.insert(t3.get().to_string(), json!("pad"));
    }

    let make_args = |run_immediately: bool| {
        json!({
            "target": {
                "target_integrated_lufs": -14.0,
                "lufs_tolerance_db": 1.0,
                "max_true_peak_dbtp": -1.0,
                "track_roles": Value::Object(roles.clone())
            },
            "sample_rate_hz": 48000,
            "render_seed": 202605,
            "optimizer_seed": 778899,
            "start_tick": 0,
            "end_tick": 1920,
            "max_iterations": 8,
            "rollback_on_non_convergence": false,
            "run_immediately": run_immediately
        })
    };

    let imm_val = host_a
        .call_tool("daw_automix_start", make_args(true))
        .unwrap();
    let mut step_val = host_b
        .call_tool("daw_automix_start", make_args(false))
        .unwrap();
    assert_eq!(step_val["stage"], "optimizing");

    while step_val["stage"] == "optimizing" {
        step_val = host_b
            .call_tool("daw_automix_step", json!({ "max_steps": 3 }))
            .unwrap();
    }

    let mut snap_a: AutoMixSessionSnapshot = serde_json::from_value(imm_val).unwrap();
    let mut snap_b: AutoMixSessionSnapshot = serde_json::from_value(step_val).unwrap();
    assert_eq!(snap_a.stage, AutoMixStage::ReadyForReview);
    assert_eq!(snap_b.stage, AutoMixStage::ReadyForReview);
    snap_a.preview_session_id = None;
    snap_b.preview_session_id = None;
    if let Some(ov) = snap_a.diff_overlay.as_mut() {
        ov.session_id = None;
    }
    if let Some(ov) = snap_b.diff_overlay.as_mut() {
        ov.session_id = None;
    }
    assert_eq!(
        serde_json::to_string(&snap_a).unwrap(),
        serde_json::to_string(&snap_b).unwrap()
    );

    let prev_a = host_a
        .call_tool(
            "daw_automix_preview",
            json!({ "session_id": snap_a.session_id.get(), "slot": "candidate_b", "candidate_index": 0 }),
        )
        .unwrap();
    let prev_b = host_b
        .call_tool(
            "daw_automix_preview",
            json!({ "session_id": snap_b.session_id.get(), "slot": "candidate_b", "candidate_index": 0 }),
        )
        .unwrap();
    let mut diff_a: DiffOverlaySnapshot =
        serde_json::from_value(prev_a["diff_overlay"].clone()).unwrap();
    let mut diff_b: DiffOverlaySnapshot =
        serde_json::from_value(prev_b["diff_overlay"].clone()).unwrap();
    diff_a.session_id = None;
    diff_b.session_id = None;
    assert_eq!(
        serde_json::to_string(&diff_a).unwrap(),
        serde_json::to_string(&diff_b).unwrap()
    );

    let res_resp = send_stdio_request(
        &mut host_a,
        json!({
            "jsonrpc": "2.0",
            "id": "read-automix-res",
            "method": "resources/read",
            "params": { "uri": RESOURCE_AUTOMIX_SESSION }
        }),
    );
    assert!(res_resp["error"].is_null());
    let text = res_resp["result"]["contents"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed["available"], true);
    assert_eq!(parsed["session"]["session_id"], snap_a.session_id.get());
}

#[test]
fn automix_converges_loudness_true_peak_masking_and_respects_locked_tracks() {
    let (mut host, tracks) = hot_demo_host();
    let locked_tid = *tracks.last().unwrap();
    let before_project = host.bus().snapshot();
    let before_topology = topology_signature(&before_project);
    let locked_track_before = before_project.tracks.get(&locked_tid).unwrap().clone();
    let rev_before = host.bus().revision();
    let undo_before = host.bus().undo_depth();

    let started = host
        .call_tool(
            "daw_automix_start",
            json!({
                "target": {
                    "target_integrated_lufs": -14.0,
                    "lufs_tolerance_db": 1.0,
                    "max_true_peak_dbtp": -1.0,
                    "loudness_weight": 1.0,
                    "masking_penalty_weight": 0.6,
                    "dynamics_weight": 0.4,
                    "regularization_weight": 0.15
                },
                "locked_track_ids": [locked_tid.get()],
                "allow_eq_adjust": true,
                "allow_send_adjust": true,
                "allow_master_fx_adjust": true,
                "sample_rate_hz": 48000,
                "render_seed": 42,
                "optimizer_seed": 1337,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 10,
                "rollback_on_non_convergence": false,
                "run_immediately": true
            }),
        )
        .unwrap();

    let snap: AutoMixSessionSnapshot = serde_json::from_value(started).unwrap();
    assert_eq!(snap.stage, AutoMixStage::ReadyForReview);
    assert!(!snap.baseline_masking_findings.is_empty());

    let best = snap.best_candidate.as_ref().unwrap();
    assert!(best.feasible);
    assert!(best.report.true_peak_dbtp <= -1.0 + 1e-6);
    assert_eq!(best.report.core.clip_sample_count, 0);
    assert_eq!(best.report.core.nan_inf_count, 0);
    assert!(best.baseline_masking_score > 0.0);

    let baseline_lufs = snap.baseline_report.as_ref().unwrap().integrated_lufs;
    let best_lufs = best.report.integrated_lufs;
    assert!((best_lufs - (-14.0)).abs() < (baseline_lufs - (-14.0)).abs());
    assert!(best.total_masking_score <= best.baseline_masking_score + 1e-9);
    assert!(best.loss < best.baseline_loss);

    let prev_orig = host
        .call_tool(
            "daw_automix_preview",
            json!({ "session_id": snap.session_id.get(), "slot": "baseline_a", "candidate_index": 0 }),
        )
        .unwrap();
    assert_eq!(prev_orig["snapshot"]["stage"], "previewing_candidate");

    let prev_cand = host
        .call_tool(
            "daw_automix_preview",
            json!({ "session_id": snap.session_id.get(), "slot": "candidate_b", "candidate_index": 0 }),
        )
        .unwrap();
    assert_eq!(prev_cand["snapshot"]["active_slot"], "candidate_b");

    let applied = host
        .call_tool(
            "daw_automix_apply",
            json!({
                "session_id": snap.session_id.get(),
                "candidate_index": 0,
                "expected_revision": rev_before.get()
            }),
        )
        .unwrap();
    assert_eq!(applied["snapshot"]["stage"], "applied");
    assert_eq!(host.bus().revision().get(), rev_before.get() + 1);
    assert_eq!(host.bus().undo_depth(), undo_before + 1);
    assert!(host.active_preview().is_none());

    let after_project = host.bus().snapshot();
    assert_eq!(topology_signature(&after_project), before_topology);
    assert_eq!(
        after_project.tracks.get(&locked_tid).unwrap(),
        &locked_track_before
    );

    let rolled = host
        .call_tool(
            "daw_automix_rollback",
            json!({ "session_id": snap.session_id.get() }),
        )
        .unwrap();
    assert_eq!(rolled["snapshot"]["stage"], "rolled_back");

    let restored_project = host.bus().snapshot();
    assert_eq!(restored_project.tracks, before_project.tracks);
    assert_eq!(restored_project.master_fx, before_project.master_fx);
}

#[test]
fn automix_safe_rollback_concurrency_conflict_and_three_way_mutual_exclusion() {
    let mut host = demo_host();
    let track_id = *host.bus().snapshot().tracks.keys().next().unwrap();

    let rev_before = host.bus().revision();
    let next_id_before = host.bus().snapshot().id_allocator.peek_next();
    let undo_before = host.bus().undo_depth();

    let non_conv = host
        .call_tool(
            "daw_automix_start",
            json!({
                "target": {
                    "target_integrated_lufs": -3.0,
                    "lufs_tolerance_db": 0.1,
                    "max_true_peak_dbtp": -12.0
                },
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 3,
                "target_loss_threshold": 0.00001,
                "rollback_on_non_convergence": true,
                "run_immediately": true
            }),
        )
        .unwrap();
    assert_eq!(non_conv["stage"], "rolled_back");
    assert_eq!(host.bus().revision(), rev_before);
    assert_eq!(
        host.bus().snapshot().id_allocator.peek_next(),
        next_id_before
    );
    assert_eq!(host.bus().undo_depth(), undo_before);

    let started = host
        .call_tool(
            "daw_automix_start",
            json!({
                "target": {
                    "target_integrated_lufs": -14.0,
                    "max_true_peak_dbtp": -1.0
                },
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 4,
                "rollback_on_non_convergence": false,
                "run_immediately": true
            }),
        )
        .unwrap();
    let snap: AutoMixSessionSnapshot = serde_json::from_value(started).unwrap();
    assert_eq!(snap.stage, AutoMixStage::ReadyForReview);

    let preview_conflict = host
        .call_tool(
            "daw_preview_begin",
            json!({
                "label": "Blocked during automix",
                "commands": [{ "type": "rename_project", "name": "Blocked" }]
            }),
        )
        .unwrap_err();
    assert_eq!(preview_conflict.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    let a2p_conflict = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "target_features": { "integrated_lufs": -14.0 },
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap_err();
    assert_eq!(a2p_conflict.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    let dup_automix_conflict = host
        .call_tool(
            "daw_automix_start",
            json!({
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 2
            }),
        )
        .unwrap_err();
    assert_eq!(
        dup_automix_conflict.rpc_code(),
        ERR_PREVIEW_SESSION_CONFLICT
    );

    host.call_tool(
        "daw_set_track_mix",
        json!({ "track_id": track_id.get(), "gain_db": -1.5 }),
    )
    .unwrap();

    let conflict_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "automix-rev-conflict",
            "method": "tools/call",
            "params": {
                "name": "daw_automix_apply",
                "arguments": { "session_id": snap.session_id.get() }
            }
        }),
    );
    assert_eq!(conflict_resp["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert!(conflict_resp["error"]["data"]["conflict"].is_object());

    host.call_tool(
        "daw_automix_rollback",
        json!({ "session_id": snap.session_id.get() }),
    )
    .unwrap();

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "Active preview blocks automix",
            "commands": [{ "type": "rename_project", "name": "Active Preview" }]
        }),
    )
    .unwrap();

    let blocked_by_preview = host
        .call_tool(
            "daw_automix_start",
            json!({
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 2
            }),
        )
        .unwrap_err();
    assert_eq!(blocked_by_preview.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    host.call_tool("daw_preview_discard", json!({})).unwrap();
}

#[test]
fn protocol_schema_bidirectional_registration_covers_all_session_tools_and_resources() {
    let mut host = demo_host();

    let tools = all_tool_descriptors();
    let tool_names: BTreeSet<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(tool_names.len(), tools.len());

    let expected_session_tools = [
        "daw_audio_to_patch_start",
        "daw_audio_to_patch_step",
        "daw_audio_to_patch_status",
        "daw_audio_to_patch_preview",
        "daw_audio_to_patch_apply",
        "daw_audio_to_patch_rollback",
        "daw_automix_start",
        "daw_automix_step",
        "daw_automix_status",
        "daw_automix_preview",
        "daw_automix_apply",
        "daw_automix_rollback",
    ];
    for name in expected_session_tools {
        assert!(tool_names.contains(name), "missing tool schema: {name}");
    }

    let resources = all_resource_descriptors();
    let resource_uris: BTreeSet<&str> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert_eq!(resource_uris.len(), resources.len());
    assert!(resource_uris.contains(RESOURCE_AUDIO_TO_PATCH_SESSION));
    assert!(resource_uris.contains(RESOURCE_AUTOMIX_SESSION));

    for res in &resources {
        let resp = send_stdio_request(
            &mut host,
            json!({
                "jsonrpc": "2.0",
                "id": format!("read-{}", res.uri),
                "method": "resources/read",
                "params": { "uri": res.uri }
            }),
        );
        assert!(
            resp["error"].is_null(),
            "resource {} failed to read: {}",
            res.uri,
            resp
        );
    }
}
