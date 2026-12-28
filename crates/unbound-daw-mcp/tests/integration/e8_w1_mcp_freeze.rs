use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_daw_core::bus::{BusError, HistoryConfig};
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_ENTITY_OR_ID, ERR_MODEL_OR_PATCH_INVARIANT,
    ERR_TELEMETRY_RENDER_INVALID, ERR_TRACK_FROZEN_WRITE_PROTECTED, JSONRPC_INVALID_PARAMS,
    McpError, McpSessionHost, all_tool_descriptors,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn rpc_call_tool(host: &mut McpSessionHost, id: i64, name: &str, arguments: Value) -> Value {
    let line = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments
        }
    })
    .to_string();
    let resp = host.handle_json_rpc_line(&line).expect("json-rpc response");
    serde_json::to_value(resp).unwrap()
}

fn unwrap_tool_payload(resp: &Value) -> Value {
    assert!(
        resp["error"].is_null(),
        "expected success response, got error: {resp}"
    );
    let text = resp["result"]["content"][0]["text"]
        .as_str()
        .expect("tool text content");
    serde_json::from_str(text).expect("valid tool json payload")
}

#[test]
fn e8_freeze_tools_are_registered_with_strict_schemas() {
    let descriptors = all_tool_descriptors();
    let by_name: BTreeMap<String, Value> = descriptors
        .into_iter()
        .map(|d| (d.name, d.input_schema))
        .collect();

    for tool in [
        "daw_freeze_track",
        "daw_unfreeze_track",
        "daw_bounce_in_place",
        "daw_analyze_track_stems",
    ] {
        let schema = by_name
            .get(tool)
            .unwrap_or_else(|| panic!("missing tool descriptor {tool}"));
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    let mut host = demo_host();
    let unknown_field = rpc_call_tool(
        &mut host,
        1,
        "daw_freeze_track",
        json!({ "track_id": 1, "unexpected_flag": true }),
    );
    assert_eq!(unknown_field["error"]["code"], JSONRPC_INVALID_PARAMS);
    assert_eq!(unknown_field["error"]["data"]["code"], "invalid_params");
}

#[test]
fn freeze_unfreeze_roundtrip_is_deterministic_and_enforces_invariants() {
    let mut host = demo_host();
    let track_id = host
        .bus()
        .snapshot()
        .tracks
        .keys()
        .next()
        .copied()
        .unwrap()
        .get();
    let initial_rev = host.bus().revision().get();

    let unfrozen_err = rpc_call_tool(
        &mut host,
        1,
        "daw_unfreeze_track",
        json!({ "track_id": track_id }),
    );
    assert_eq!(unfrozen_err["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(unfrozen_err["error"]["data"]["code"], "track_not_frozen");
    assert_eq!(unfrozen_err["error"]["data"]["track_id"], track_id);

    let conflict_err = rpc_call_tool(
        &mut host,
        2,
        "daw_freeze_track",
        json!({ "track_id": track_id, "expected_revision": initial_rev + 99 }),
    );
    assert_eq!(conflict_err["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert_eq!(
        conflict_err["error"]["data"]["code"],
        "base_revision_conflict"
    );

    let gate_fail = rpc_call_tool(
        &mut host,
        3,
        "daw_freeze_track",
        json!({
            "track_id": track_id,
            "sample_rate_hz": 22050,
            "tail_seconds": 0.25,
            "enforce_acoustic_gate": true,
            "policy": {
                "profile": "custom",
                "min_rms_dbfs": 10.0
            }
        }),
    );
    assert_eq!(gate_fail["error"]["code"], ERR_TELEMETRY_RENDER_INVALID);
    assert_eq!(gate_fail["error"]["data"]["code"], "acoustic_gate_failed");
    assert!(gate_fail["error"]["data"]["verdict"].is_object());
    assert!(gate_fail["error"]["data"]["export_summary"].is_object());
    assert_eq!(host.bus().revision().get(), initial_rev);

    let first_freeze = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        4,
        "daw_freeze_track",
        json!({
            "track_id": track_id,
            "expected_revision": initial_rev,
            "sample_rate_hz": 22050,
            "tail_seconds": 0.25,
            "seed": 7
        }),
    ));
    assert_eq!(first_freeze["mode"], "commit");
    assert_eq!(first_freeze["track_id"], track_id);
    assert_eq!(first_freeze["freeze_state"]["status"], "frozen");
    let sha1 = first_freeze["freeze_state"]["asset_meta"]["sha256_hex"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(sha1.len(), 64);
    assert!(
        sha1.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    assert!(first_freeze["acoustic_report"].is_object());
    assert!(first_freeze["acoustic_verdict"].is_object());
    assert!(first_freeze["export_summary"].is_object());
    assert!(
        first_freeze["compact_loudness"]
            .as_str()
            .unwrap()
            .contains("LUFS")
    );

    let tracks_res = host.read_resource("daw://project/tracks").unwrap();
    let frozen_entry = tracks_res["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["track_id"] == track_id)
        .unwrap();
    assert_eq!(frozen_entry["is_frozen"], true);

    let dup_err = rpc_call_tool(
        &mut host,
        5,
        "daw_freeze_track",
        json!({ "track_id": track_id, "sample_rate_hz": 22050, "tail_seconds": 0.25 }),
    );
    assert_eq!(dup_err["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(dup_err["error"]["data"]["code"], "track_already_frozen");
    assert_eq!(dup_err["error"]["data"]["track_id"], track_id);

    let unfreeze = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        6,
        "daw_unfreeze_track",
        json!({ "track_id": track_id }),
    ));
    assert_eq!(unfreeze["freeze_state"]["status"], "unfrozen");
    assert_eq!(unfreeze["previous_sha256_hex"], sha1);

    let second_freeze = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        7,
        "daw_freeze_track",
        json!({
            "track_id": track_id,
            "sample_rate_hz": 22050,
            "tail_seconds": 0.25,
            "seed": 7
        }),
    ));
    assert_eq!(
        second_freeze["freeze_state"]["asset_meta"]["sha256_hex"],
        sha1
    );
}

#[test]
fn frozen_write_protection_maps_to_32006_and_bounce_modes_work() {
    let mut host = demo_host();
    let track_id_typed = host.bus().snapshot().tracks.keys().next().copied().unwrap();
    let track_id = track_id_typed.get();

    let direct_rpc = McpError::Bus(BusError::TrackFrozenWriteProtected {
        track_id: track_id_typed,
    })
    .to_rpc_error();
    assert_eq!(direct_rpc.code, ERR_TRACK_FROZEN_WRITE_PROTECTED);
    assert_eq!(direct_rpc.code, -32006);
    let direct_data = direct_rpc.data.unwrap();
    assert_eq!(direct_data["code"], "track_frozen_write_protected");
    assert_eq!(direct_data["track_id"], track_id);

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        1,
        "daw_freeze_track",
        json!({
            "track_id": track_id,
            "sample_rate_hz": 22050,
            "tail_seconds": 0.2
        }),
    ));

    let blocked = rpc_call_tool(
        &mut host,
        2,
        "daw_bounce_in_place",
        json!({
            "track_id": track_id,
            "target_mode": "replace_clips_in_place",
            "sample_rate_hz": 22050,
            "tail_seconds": 0.2
        }),
    );
    assert_eq!(blocked["error"]["code"], ERR_TRACK_FROZEN_WRITE_PROTECTED);
    assert_eq!(blocked["error"]["code"], -32006);
    assert_eq!(
        blocked["error"]["data"]["code"],
        "track_frozen_write_protected"
    );
    assert_eq!(blocked["error"]["data"]["track_id"], track_id);
    assert!(blocked["error"]["data"]["remediation"].is_string());

    let new_track_bounce = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        3,
        "daw_bounce_in_place",
        json!({
            "track_id": track_id,
            "target_mode": "new_audio_track_mute_source",
            "range_ticks": { "start_tick": 0, "end_tick": 1920 },
            "tail_seconds": 0.2,
            "normalize_peak_dbfs": -1.5,
            "sample_rate_hz": 22050
        }),
    ));
    assert_eq!(new_track_bounce["source_track_id"], track_id);
    assert_eq!(new_track_bounce["created_track"], true);
    assert_eq!(new_track_bounce["source_muted"], true);
    assert_eq!(
        new_track_bounce["target_mode"],
        "new_audio_track_mute_source"
    );
    assert_ne!(new_track_bounce["target_track_id"], track_id);
    assert_eq!(new_track_bounce["sha256_hex"].as_str().unwrap().len(), 64);

    let snapshot = host.bus().snapshot();
    assert!(snapshot.tracks[&track_id_typed].mute);

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        4,
        "daw_unfreeze_track",
        json!({ "track_id": track_id }),
    ));
    let replace_bounce = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        5,
        "daw_bounce_in_place",
        json!({
            "track_id": track_id,
            "target_mode": "replace_clips_in_place",
            "range_ticks": { "start_tick": 0, "end_tick": 1920 },
            "tail_seconds": 0.2,
            "sample_rate_hz": 22050
        }),
    ));
    assert_eq!(replace_bounce["source_track_id"], track_id);
    assert_eq!(replace_bounce["target_track_id"], track_id);
    assert_eq!(replace_bounce["created_track"], false);
    assert_eq!(replace_bounce["source_muted"], false);
    let after_replace = host.bus().snapshot();
    assert!(after_replace.tracks[&track_id_typed].clips.is_empty());
    assert_eq!(after_replace.tracks[&track_id_typed].audio_clips.len(), 1);
}

#[test]
fn analyze_track_stems_returns_telemetry_and_deterministic_freeze_ranking() {
    let mut host = demo_host();
    let track_ids: Vec<u64> = host
        .bus()
        .snapshot()
        .tracks
        .keys()
        .map(|id| id.get())
        .collect();
    assert!(track_ids.len() >= 2);
    let frozen_tid = track_ids[0];

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        1,
        "daw_freeze_track",
        json!({
            "track_id": frozen_tid,
            "sample_rate_hz": 22050,
            "tail_seconds": 0.15
        }),
    ));

    let empty_err = rpc_call_tool(
        &mut host,
        2,
        "daw_analyze_track_stems",
        json!({ "track_ids": [] }),
    );
    assert_eq!(empty_err["error"]["code"], JSONRPC_INVALID_PARAMS);

    let missing_err = rpc_call_tool(
        &mut host,
        3,
        "daw_analyze_track_stems",
        json!({ "track_ids": [999_999] }),
    );
    assert_eq!(missing_err["error"]["code"], ERR_ENTITY_OR_ID);
    assert_eq!(missing_err["error"]["data"]["code"], "track_not_found");

    let analysis = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        4,
        "daw_analyze_track_stems",
        json!({
            "range_ticks": { "start_tick": 0, "end_tick": 1920 },
            "sample_rate_hz": 22050,
            "seed": 3,
            "cpu_saving_threshold": 0.15
        }),
    ));
    assert_eq!(analysis["mode"], "commit");
    assert_eq!(analysis["sample_rate_hz"], 22050);
    assert_eq!(analysis["analyzed_track_count"], track_ids.len());
    assert_eq!(analysis["frozen_track_count"], 1);

    let stems = analysis["stems"].as_array().unwrap();
    assert_eq!(stems.len(), track_ids.len());
    for pair in stems.windows(2) {
        assert!(pair[0]["track_id"].as_u64().unwrap() < pair[1]["track_id"].as_u64().unwrap());
    }

    let frozen_stem = stems
        .iter()
        .find(|s| s["track_id"].as_u64().unwrap() == frozen_tid)
        .unwrap();
    assert_eq!(frozen_stem["is_frozen"], true);
    assert_eq!(frozen_stem["active_dsp_nodes"], 0);
    assert_eq!(frozen_stem["estimated_cpu_saving_ratio"], 0.0);
    assert_eq!(frozen_stem["freeze_recommended"], false);

    let recs = analysis["freeze_recommendations"].as_array().unwrap();
    assert_eq!(analysis["recommended_freeze_count"], recs.len());
    assert!(
        recs.iter()
            .all(|r| r["track_id"].as_u64().unwrap() != frozen_tid)
    );
    for (idx, rec) in recs.iter().enumerate() {
        assert_eq!(rec["rank"].as_u64().unwrap(), (idx + 1) as u64);
    }

    let preview_resp = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        5,
        "daw_unfreeze_track",
        json!({
            "track_id": frozen_tid,
            "mode": "preview",
            "label": "Preview unfreeze"
        }),
    ));
    assert_eq!(preview_resp["mode"], "preview");
    assert_eq!(preview_resp["freeze_state"]["status"], "unfrozen");
    assert!(host.active_preview().is_some());
}
