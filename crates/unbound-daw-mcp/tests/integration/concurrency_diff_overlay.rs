use std::io::Cursor;

use serde_json::{Value, json};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_dsp::{NODE_KIND_FX_SVF_FILTER, build_demo_project};
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, McpSessionHost, RESOURCE_PREVIEW_DIFF_OVERLAY, run_stdio_loop,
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
fn interleaved_stdio_sessions_surface_structured_revision_conflict_with_zero_pollution() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let initial_rev = host.bus().revision().get();

    let session_a_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "session-a-1",
            "method": "tools/call",
            "params": {
                "name": "daw_apply_transaction",
                "arguments": {
                    "label": "Session A cutoff tweak",
                    "expected_revision": initial_rev,
                    "commands": [{
                        "type": "set_patch_node_param",
                        "track_id": track_id.get(),
                        "node_id": filter_node_id.get(),
                        "key": "cutoff_hz",
                        "value": { "type": "float", "value": 1800.0 }
                    }]
                }
            }
        }),
    );
    assert!(session_a_resp["error"].is_null());

    let after_a_rev = host.bus().revision();
    let after_a_next_id = host.bus().snapshot().id_allocator.peek_next();
    let after_a_undo_depth = host.bus().undo_depth();

    let session_b_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "session-b-1",
            "method": "tools/call",
            "params": {
                "name": "daw_apply_transaction",
                "arguments": {
                    "label": "Session B stale tweak",
                    "expected_revision": initial_rev,
                    "commands": [{
                        "type": "set_patch_node_param",
                        "track_id": track_id.get(),
                        "node_id": filter_node_id.get(),
                        "key": "cutoff_hz",
                        "value": { "type": "float", "value": 600.0 }
                    }]
                }
            }
        }),
    );

    assert_eq!(session_b_resp["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    let data = &session_b_resp["error"]["data"];
    assert_eq!(data["code"], "base_revision_conflict");
    assert_eq!(data["expected_revision"], initial_rev);
    assert_eq!(data["actual_revision"], after_a_rev.get());

    let conflict = &data["conflict"];
    assert_eq!(conflict["expected_revision"], initial_rev);
    assert_eq!(conflict["actual_revision"], after_a_rev.get());
    assert_eq!(conflict["latest_actor"], "agent");
    assert_eq!(conflict["latest_label"], "Session A cutoff tweak");
    assert!(!conflict["affected_entities"].as_array().unwrap().is_empty());

    assert_eq!(host.bus().revision(), after_a_rev);
    assert_eq!(
        host.bus().snapshot().id_allocator.peek_next(),
        after_a_next_id
    );
    assert_eq!(host.bus().undo_depth(), after_a_undo_depth);
}

#[test]
fn preview_commit_conflict_returns_structured_conflict_metadata() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "Preview filter change",
            "commands": [{
                "type": "set_patch_node_param",
                "track_id": track_id.get(),
                "node_id": filter_node_id.get(),
                "key": "cutoff_hz",
                "value": { "type": "float", "value": 950.0 }
            }]
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_patch_param",
        json!({
            "track_id": track_id.get(),
            "node_id": filter_node_id.get(),
            "key": "cutoff_hz",
            "value": { "type": "float", "value": 4200.0 }
        }),
    )
    .unwrap();

    let commit_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "commit-conflict",
            "method": "tools/call",
            "params": {
                "name": "daw_preview_commit",
                "arguments": {}
            }
        }),
    );

    assert_eq!(commit_resp["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    let conflict = &commit_resp["error"]["data"]["conflict"];
    assert_eq!(conflict["expected_revision"], 0);
    assert_eq!(conflict["actual_revision"], 1);
    assert!(!conflict["affected_entities"].as_array().unwrap().is_empty());
}

#[test]
fn diff_overlay_resource_and_export_tool_report_note_and_param_overlays() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let inactive = host.read_resource(RESOURCE_PREVIEW_DIFF_OVERLAY).unwrap();
    assert_eq!(inactive["active"], false);
    assert!(inactive["overlay"].is_null());

    let clip_id = host
        .bus()
        .snapshot()
        .tracks
        .get(&track_id)
        .unwrap()
        .clips
        .keys()
        .next()
        .copied()
        .unwrap();

    let rev_before = host.bus().revision().get();

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "Ghost overlay edit",
            "commands": [
                {
                    "type": "set_patch_node_param",
                    "track_id": track_id.get(),
                    "node_id": filter_node_id.get(),
                    "key": "cutoff_hz",
                    "value": { "type": "float", "value": 1100.0 }
                },
                {
                    "type": "add_midi_note",
                    "track_id": track_id.get(),
                    "clip_id": clip_id.get(),
                    "note": {
                        "id": 999001,
                        "start_offset": 0,
                        "duration": 480,
                        "pitch": 72,
                        "velocity": 100
                    }
                }
            ]
        }),
    )
    .unwrap();

    let active_res = host.read_resource(RESOURCE_PREVIEW_DIFF_OVERLAY).unwrap();
    assert_eq!(active_res["active"], true);
    let preview_overlay = &active_res["overlay"];
    assert_eq!(preview_overlay["before_revision"], rev_before);
    assert!(
        !preview_overlay["param_overlays"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !preview_overlay["note_overlays"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let exported_preview = host
        .call_tool("daw_export_diff_overlay", json!({ "source": "preview" }))
        .unwrap();
    assert_eq!(exported_preview, *preview_overlay);

    host.call_tool("daw_preview_commit", json!({})).unwrap();
    let rev_after = host.bus().revision().get();
    assert_eq!(rev_after, rev_before + 1);

    let exported_revisions = host
        .call_tool(
            "daw_export_diff_overlay",
            json!({
                "source": "revisions",
                "from_revision": rev_before,
                "to_revision": rev_after
            }),
        )
        .unwrap();
    assert_eq!(exported_revisions["before_revision"], rev_before);
    assert_eq!(exported_revisions["after_revision"], rev_after);
    assert!(
        !exported_revisions["param_overlays"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        !exported_revisions["note_overlays"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
