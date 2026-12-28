use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_TRACK_FROZEN_WRITE_PROTECTED, JSONRPC_INVALID_PARAMS,
    McpSessionHost, all_tool_descriptors,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn first_track_and_clip(host: &McpSessionHost) -> (u64, u64) {
    let snapshot = host.bus().snapshot();
    for (&track_id, track) in &snapshot.tracks {
        if let Some((&clip_id, clip)) = track.clips.iter().next()
            && !clip.notes.is_empty()
        {
            return (track_id.get(), clip_id.get());
        }
    }
    panic!("demo project must contain at least one non-empty MIDI clip");
}

fn rpc_call_tool(host: &mut McpSessionHost, id: i64, name: &str, arguments: Value) -> Value {
    let line = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments }
    })
    .to_string();
    let resp = host.handle_json_rpc_line(&line).expect("json-rpc response");
    serde_json::to_value(resp).unwrap()
}

fn unwrap_tool_payload(resp: &Value) -> Value {
    assert!(resp["error"].is_null(), "expected success, got: {resp}");
    let text = resp["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).expect("valid tool json payload")
}

#[test]
fn midi_expr_tools_registered_with_strict_schemas_and_zero_ui_deps() {
    let by_name: BTreeMap<String, Value> = all_tool_descriptors()
        .into_iter()
        .map(|d| (d.name, d.input_schema))
        .collect();

    for tool in [
        "daw_midi_expr_read",
        "daw_midi_expr_write_cc",
        "daw_midi_expr_write_pitch_bend",
        "daw_midi_expr_humanize",
        "daw_midi_expr_verify_acoustics",
    ] {
        let schema = by_name
            .get(tool)
            .unwrap_or_else(|| panic!("missing {tool}"));
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    let mut host = demo_host();
    let (track_id, clip_id) = first_track_and_clip(&host);
    let err = rpc_call_tool(
        &mut host,
        1,
        "daw_midi_expr_read",
        json!({ "track_id": track_id, "clip_id": clip_id, "unexpected_param": true }),
    );
    assert_eq!(err["error"]["code"], JSONRPC_INVALID_PARAMS);
    assert_eq!(err["error"]["data"]["code"], "invalid_params");

    let cargo_toml = include_str!("../../Cargo.toml");
    for forbidden in ["cpal", "tokio", "midir", "rfd", "wgpu"] {
        assert!(!cargo_toml.contains(forbidden), "forbidden dep {forbidden}");
    }
    assert!(
        !cargo_toml.contains("unbound-ui ="),
        "forbidden direct unbound-ui crate dep"
    );
}

#[test]
fn midi_expr_cc_pitch_bend_and_humanize_are_byte_deterministic() {
    let mut host_a = demo_host();
    let mut host_b = demo_host();
    let (track_id, clip_id) = first_track_and_clip(&host_a);

    let cc_args = json!({
        "track_id": track_id,
        "clip_id": clip_id,
        "cc": 11,
        "interpolation": "exponential",
        "tension": 0.25,
        "sample_steps": 4,
        "points": [
            { "tick": 0, "value": 32 },
            { "tick": 960, "value": 120 },
            { "tick": 1920, "value": 72 }
        ]
    });
    let pb_args = json!({
        "track_id": track_id,
        "clip_id": clip_id,
        "bend_range_semitones": 2.0,
        "interpolation": "linear",
        "sample_steps": 4,
        "points": [
            { "tick": 0, "value": 0 },
            { "tick": 480, "value": 4096 },
            { "tick": 960, "value": -2048 },
            { "tick": 1440, "value": 0 }
        ]
    });
    let hum_args = json!({
        "track_id": track_id,
        "clip_id": clip_id,
        "seed": 42_007,
        "timing_range_ticks": 18,
        "velocity_range": 12
    });

    let cc_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        1,
        "daw_midi_expr_write_cc",
        cc_args.clone(),
    ));
    let cc_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        1,
        "daw_midi_expr_write_cc",
        cc_args,
    ));
    assert_eq!(cc_a["detailed_diff"], cc_b["detailed_diff"]);
    assert_eq!(cc_a["points"], cc_b["points"]);
    assert!(cc_a["point_count"].as_u64().unwrap() >= 7);

    let pb_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        2,
        "daw_midi_expr_write_pitch_bend",
        pb_args.clone(),
    ));
    let pb_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        2,
        "daw_midi_expr_write_pitch_bend",
        pb_args,
    ));
    assert_eq!(pb_a["detailed_diff"], pb_b["detailed_diff"]);
    assert_eq!(pb_a["points"], pb_b["points"]);

    let hum_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        3,
        "daw_midi_expr_humanize",
        hum_args.clone(),
    ));
    let hum_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        3,
        "daw_midi_expr_humanize",
        hum_args,
    ));
    assert_eq!(hum_a["detailed_diff"], hum_b["detailed_diff"]);
    assert_eq!(hum_a["note_deltas"], hum_b["note_deltas"]);
    assert!(hum_a["humanized_note_count"].as_u64().unwrap() > 0);

    assert_eq!(
        serde_json::to_vec(&*host_a.bus().snapshot()).unwrap(),
        serde_json::to_vec(&*host_b.bus().snapshot()).unwrap()
    );

    let read_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        4,
        "daw_midi_expr_read",
        json!({ "track_id": track_id, "clip_id": clip_id }),
    ));
    assert_eq!(read_a["cc_lanes"].as_array().unwrap().len(), 1);
    assert_eq!(read_a["cc_lanes"][0]["cc"], 11);
    assert!(read_a["pitch_bend"].is_object());
    assert!(
        read_a["notes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["humanize_seed"] == 42_007)
    );
}

#[test]
fn midi_expr_rejects_out_of_range_values_revision_conflicts_and_frozen_tracks() {
    let mut host = demo_host();
    let (track_id, clip_id) = first_track_and_clip(&host);
    let rev0 = host.bus().revision().get();

    for (req_id, tool, field, args) in [
        (
            1,
            "daw_midi_expr_write_cc",
            "cc",
            json!({ "track_id": track_id, "clip_id": clip_id, "cc": 128, "points": [{ "tick": 0, "value": 64 }] }),
        ),
        (
            2,
            "daw_midi_expr_write_cc",
            "points",
            json!({ "track_id": track_id, "clip_id": clip_id, "cc": 1, "points": [{ "tick": 0, "value": 128 }] }),
        ),
        (
            3,
            "daw_midi_expr_write_pitch_bend",
            "points",
            json!({ "track_id": track_id, "clip_id": clip_id, "points": [{ "tick": 0, "value": -8193 }] }),
        ),
        (
            4,
            "daw_midi_expr_write_pitch_bend",
            "points",
            json!({ "track_id": track_id, "clip_id": clip_id, "points": [{ "tick": 0, "value": 8192 }] }),
        ),
    ] {
        let resp = rpc_call_tool(&mut host, req_id, tool, args);
        assert_eq!(resp["error"]["code"], JSONRPC_INVALID_PARAMS);
        assert_eq!(resp["error"]["data"]["field"], field);
    }

    let conflict = rpc_call_tool(
        &mut host,
        5,
        "daw_midi_expr_write_cc",
        json!({
            "track_id": track_id,
            "clip_id": clip_id,
            "cc": 11,
            "expected_revision": rev0 + 99,
            "points": [{ "tick": 0, "value": 100 }]
        }),
    );
    assert_eq!(conflict["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert_eq!(conflict["error"]["data"]["code"], "base_revision_conflict");
    assert_eq!(host.bus().revision().get(), rev0);

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        6,
        "daw_freeze_track",
        json!({ "track_id": track_id, "sample_rate_hz": 22050, "tail_seconds": 0.15 }),
    ));
    let rev_frozen = host.bus().revision().get();

    for (req_id, tool, args) in [
        (
            7,
            "daw_midi_expr_write_cc",
            json!({
                "track_id": track_id, "clip_id": clip_id, "cc": 11,
                "expected_revision": rev_frozen, "points": [{ "tick": 0, "value": 100 }]
            }),
        ),
        (
            8,
            "daw_midi_expr_write_pitch_bend",
            json!({
                "track_id": track_id, "clip_id": clip_id,
                "expected_revision": rev_frozen, "points": [{ "tick": 0, "value": 1024 }]
            }),
        ),
        (
            9,
            "daw_midi_expr_humanize",
            json!({
                "track_id": track_id, "clip_id": clip_id, "seed": 7,
                "timing_range_ticks": 10, "velocity_range": 6, "expected_revision": rev_frozen
            }),
        ),
    ] {
        let blocked = rpc_call_tool(&mut host, req_id, tool, args);
        assert_eq!(blocked["error"]["code"], ERR_TRACK_FROZEN_WRITE_PROTECTED);
        assert_eq!(
            blocked["error"]["data"]["code"],
            "track_frozen_write_protected"
        );
        assert_eq!(blocked["error"]["data"]["track_id"], track_id);
    }
    assert_eq!(host.bus().revision().get(), rev_frozen);
}

#[test]
fn midi_expr_end_to_end_acoustic_telemetry_and_rollback_loop() {
    let mut host = demo_host();
    let (track_id, clip_id) = first_track_and_clip(&host);
    let baseline_rev = host.bus().revision().get();
    let baseline_bytes = serde_json::to_vec(&*host.bus().snapshot()).unwrap();

    let preview_cc = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        1,
        "daw_midi_expr_write_cc",
        json!({
            "track_id": track_id,
            "clip_id": clip_id,
            "cc": 11,
            "mode": "preview",
            "expected_revision": baseline_rev,
            "interpolation": "linear",
            "points": [{ "tick": 0, "value": 24 }, { "tick": 960, "value": 127 }],
            "verify_acoustics": true,
            "compare_preview": true,
            "sample_rate_hz": 22050,
            "render_seed": 3
        }),
    ));
    assert_eq!(preview_cc["mode"], "preview");
    assert_eq!(
        preview_cc["acoustic_verification"]["kind"],
        "preview_ab_comparison"
    );
    assert!(
        preview_cc["acoustic_verification"]["comparison"]["delta"]["delta_integrated_lufs"]
            .as_f64()
            .unwrap()
            .is_finite()
    );

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        2,
        "daw_preview_commit",
        json!({}),
    ));
    let rev_after_cc = host.bus().revision().get();
    assert!(rev_after_cc > baseline_rev);

    let committed_hum = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        3,
        "daw_midi_expr_humanize",
        json!({
            "track_id": track_id,
            "clip_id": clip_id,
            "seed": 99,
            "timing_range_ticks": 12,
            "velocity_range": 8,
            "expected_revision": rev_after_cc,
            "verify_acoustics": true,
            "sample_rate_hz": 22050,
            "render_seed": 3
        }),
    ));
    assert_eq!(committed_hum["mode"], "commit");
    assert_eq!(
        committed_hum["acoustic_verification"]["kind"],
        "single_render"
    );
    assert!(
        committed_hum["acoustic_verification"]["integrated_lufs"]
            .as_f64()
            .unwrap()
            .is_finite()
    );
    assert!(
        committed_hum["acoustic_verification"]["true_peak_dbtp"]
            .as_f64()
            .unwrap()
            .is_finite()
    );
    assert!(
        committed_hum["acoustic_verification"]["dynamic_range_db"]
            .as_f64()
            .unwrap()
            >= 0.0
    );

    let standalone = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        4,
        "daw_midi_expr_verify_acoustics",
        json!({ "track_id": track_id, "clip_id": clip_id, "sample_rate_hz": 22050, "seed": 3 }),
    ));
    assert_eq!(standalone["kind"], "single_render");
    assert!(standalone["verdict"].is_object());
    assert!(standalone["export_summary"].is_object());

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        5,
        "daw_history_rollback_to_revision",
        json!({ "target_revision": baseline_rev, "label": "Rollback MIDI expression test" }),
    ));

    let restored_read = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        6,
        "daw_midi_expr_read",
        json!({ "track_id": track_id, "clip_id": clip_id }),
    ));
    assert!(restored_read["cc_lanes"].as_array().unwrap().is_empty());
    assert!(restored_read["pitch_bend"].is_null());
    assert!(
        restored_read["notes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["humanize_seed"].is_null())
    );

    let mut restored_snap = (*host.bus().snapshot()).clone();
    restored_snap.revision = ProjectRevision::new(baseline_rev);
    assert_eq!(serde_json::to_vec(&restored_snap).unwrap(), baseline_bytes);
}
