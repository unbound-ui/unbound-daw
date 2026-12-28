use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_daw_core::audio_clip::AudioAssetRef;
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_MODEL_OR_PATCH_INVARIANT, ERR_TRACK_FROZEN_WRITE_PROTECTED,
    JSONRPC_INVALID_PARAMS, McpSessionHost, all_tool_descriptors,
};

fn demo_host_with_asset() -> (McpSessionHost, u64, u64) {
    let mut project = (*build_demo_project().unwrap()).clone();
    let asset_id = AudioAssetId::new(1);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("Whitebox Drum Kit").unwrap(),
            relative_path: "samples/whitebox_kit.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0x0123_4567_89ab_cdef,
            extra_fields: BTreeMap::new(),
        },
    );
    let track_id = project
        .tracks
        .keys()
        .next()
        .copied()
        .expect("demo project must contain at least one track")
        .get();
    let host = McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap();
    (host, track_id, asset_id.get())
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

fn sample_matrix_json(track_id: u64, asset_id: u64) -> Value {
    json!({
        "track_id": track_id,
        "name": "M3 Whitebox Drum Matrix",
        "max_polyphony": 16,
        "choke_fade_ms": 6.0,
        "zones": [
            {
                "zone_id": 1,
                "name": "Kick Main",
                "asset_id": asset_id,
                "key_range": { "low": 36, "high": 36 },
                "root_key": 36,
                "velocity_range": { "low": 1, "high": 127 },
                "start_frame": 0,
                "end_frame": 24000,
                "pitch_semitones": 0,
                "pitch_cents": 0.0,
                "gain_db": -1.0,
                "pan": 0.0,
                "filter_adsr": {
                    "filter_kind": "low_pass",
                    "cutoff_hz": 12000.0,
                    "resonance": 0.15,
                    "attack_ms": 1.0,
                    "decay_ms": 180.0,
                    "sustain": 0.2,
                    "release_ms": 120.0,
                    "envelope_amount": 0.1
                },
                "round_robin_group": 1,
                "round_robin_order": 0
            },
            {
                "zone_id": 2,
                "name": "Closed Hat",
                "asset_id": asset_id,
                "key_range": { "low": 42, "high": 42 },
                "root_key": 42,
                "velocity_range": { "low": 1, "high": 127 },
                "start_frame": 0,
                "end_frame": 16000,
                "pitch_semitones": 0,
                "pitch_cents": 0.0,
                "gain_db": -3.0,
                "pan": 0.15,
                "filter_adsr": {
                    "filter_kind": "high_pass",
                    "cutoff_hz": 4500.0,
                    "resonance": 0.2,
                    "attack_ms": 0.5,
                    "decay_ms": 90.0,
                    "sustain": 0.1,
                    "release_ms": 60.0,
                    "envelope_amount": 0.0
                },
                "round_robin_order": 0,
                "choke_group": 1
            },
            {
                "zone_id": 3,
                "name": "Open Hat",
                "asset_id": asset_id,
                "key_range": { "low": 46, "high": 46 },
                "root_key": 46,
                "velocity_range": { "low": 1, "high": 127 },
                "start_frame": 0,
                "end_frame": 32000,
                "pitch_semitones": 0,
                "pitch_cents": 0.0,
                "gain_db": -3.0,
                "pan": -0.15,
                "filter_adsr": {
                    "filter_kind": "high_pass",
                    "cutoff_hz": 3800.0,
                    "resonance": 0.15,
                    "attack_ms": 1.0,
                    "decay_ms": 280.0,
                    "sustain": 0.25,
                    "release_ms": 180.0,
                    "envelope_amount": 0.0
                },
                "round_robin_order": 0,
                "choke_group": 1
            }
        ]
    })
}

fn external_sidechain_json(track_id: u64) -> Value {
    json!({
        "target": { "kind": "master" },
        "source": { "kind": "track", "track_id": track_id },
        "threshold_db": -26.0,
        "ratio": 6.0,
        "attack_ms": 2.0,
        "release_ms": 120.0,
        "knee_db": 4.0,
        "wet_mix": 1.0
    })
}

#[test]
fn sampler_mastering_tools_registered_with_strict_schemas_and_zero_ui_deps() {
    let by_name: BTreeMap<String, Value> = all_tool_descriptors()
        .into_iter()
        .map(|d| (d.name, d.input_schema))
        .collect();

    for tool in [
        "daw_sampler_mastering_read",
        "daw_sampler_matrix_configure",
        "daw_mastering_apply_preset",
        "daw_mastering_configure_macros",
        "daw_sampler_mastering_verify_acoustics",
        "daw_sampler_mastering_rollback",
    ] {
        let schema = by_name
            .get(tool)
            .unwrap_or_else(|| panic!("missing {tool}"));
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    for write_tool in [
        "daw_sampler_matrix_configure",
        "daw_mastering_apply_preset",
        "daw_mastering_configure_macros",
        "daw_sampler_mastering_rollback",
    ] {
        let required = by_name[write_tool]["required"].as_array().unwrap();
        assert!(
            required.contains(&json!("expected_revision")),
            "{write_tool} must require expected_revision"
        );
    }

    let (mut host, track_id, _) = demo_host_with_asset();
    let err = rpc_call_tool(
        &mut host,
        1,
        "daw_sampler_mastering_read",
        json!({ "track_id": track_id, "unknown_field": 1 }),
    );
    assert_eq!(err["error"]["code"], JSONRPC_INVALID_PARAMS);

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
fn sampler_mastering_config_and_macros_are_byte_deterministic() {
    let (mut host_a, track_id, asset_id) = demo_host_with_asset();
    let (mut host_b, _, _) = demo_host_with_asset();
    let rev0 = host_a.bus().revision().get();

    let matrix_args = json!({
        "track_id": track_id,
        "expected_revision": rev0,
        "matrix": sample_matrix_json(track_id, asset_id),
        "verify_acoustics": true,
        "sample_rate_hz": 22050,
        "duration_secs": 0.8,
        "seed": 77
    });

    let m_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        1,
        "daw_sampler_matrix_configure",
        matrix_args.clone(),
    ));
    let m_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        1,
        "daw_sampler_matrix_configure",
        matrix_args,
    ));
    assert_eq!(
        serde_json::to_vec(&m_a).unwrap(),
        serde_json::to_vec(&m_b).unwrap()
    );

    let rev1 = m_a["revision"].as_u64().unwrap();
    let preset_args = json!({
        "expected_revision": rev1,
        "preset": "streaming_balanced",
        "sidechain": external_sidechain_json(track_id),
        "verify_acoustics": true,
        "sample_rate_hz": 22050,
        "duration_secs": 0.8,
        "seed": 77
    });
    let p_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        2,
        "daw_mastering_apply_preset",
        preset_args.clone(),
    ));
    let p_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        2,
        "daw_mastering_apply_preset",
        preset_args,
    ));
    assert_eq!(
        serde_json::to_vec(&p_a).unwrap(),
        serde_json::to_vec(&p_b).unwrap()
    );

    let rev2 = p_a["revision"].as_u64().unwrap();
    let macro_args = json!({
        "expected_revision": rev2,
        "initialize_empty": true,
        "update_slots": [
            {
                "index": 0,
                "name": "Punch",
                "value": 0.65,
                "bindings": [
                    {
                        "target_param": "limiter.drive_db",
                        "min_value": 0.0,
                        "max_value": 6.0,
                        "curve": "linear"
                    }
                ]
            }
        ],
        "values": [
            { "slot_index": 1, "value": 0.45 },
            { "slot_index": 7, "value": 0.80 }
        ],
        "verify_acoustics": true,
        "sample_rate_hz": 22050,
        "duration_secs": 0.8,
        "seed": 77
    });
    let mac_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        3,
        "daw_mastering_configure_macros",
        macro_args.clone(),
    ));
    let mac_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        3,
        "daw_mastering_configure_macros",
        macro_args,
    ));
    assert_eq!(
        serde_json::to_vec(&mac_a).unwrap(),
        serde_json::to_vec(&mac_b).unwrap()
    );

    let read_a = unwrap_tool_payload(&rpc_call_tool(
        &mut host_a,
        4,
        "daw_sampler_mastering_read",
        json!({}),
    ));
    let read_b = unwrap_tool_payload(&rpc_call_tool(
        &mut host_b,
        4,
        "daw_sampler_mastering_read",
        json!({}),
    ));
    assert_eq!(
        serde_json::to_vec(&read_a).unwrap(),
        serde_json::to_vec(&read_b).unwrap()
    );
    assert_eq!(read_a["sampler_matrices"].as_array().unwrap().len(), 1);
    assert_eq!(read_a["mastering_chain"]["preset"], "streaming_balanced");
    assert_eq!(
        read_a["evaluated_macro_targets"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn sampler_mastering_rejects_revision_conflicts_frozen_tracks_and_invalid_invariants_atomically() {
    let (mut host, track_id, asset_id) = demo_host_with_asset();
    let rev0 = host.bus().revision().get();
    let baseline_read = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        1,
        "daw_sampler_mastering_read",
        json!({}),
    ));

    let conflict = rpc_call_tool(
        &mut host,
        2,
        "daw_sampler_matrix_configure",
        json!({
            "track_id": track_id,
            "expected_revision": rev0 + 5,
            "matrix": sample_matrix_json(track_id, asset_id)
        }),
    );
    assert_eq!(conflict["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert_eq!(conflict["error"]["data"]["code"], "base_revision_conflict");
    assert_eq!(host.bus().revision().get(), rev0);

    let mut invalid_matrix = sample_matrix_json(track_id, asset_id);
    invalid_matrix["zones"][0]["key_range"] = json!({ "low": 80, "high": 36 });
    let bad_zone = rpc_call_tool(
        &mut host,
        3,
        "daw_sampler_matrix_configure",
        json!({
            "track_id": track_id,
            "expected_revision": rev0,
            "matrix": invalid_matrix
        }),
    );
    assert_eq!(bad_zone["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(host.bus().revision().get(), rev0);

    let self_loop = rpc_call_tool(
        &mut host,
        4,
        "daw_mastering_apply_preset",
        json!({
            "expected_revision": rev0,
            "preset": "streaming_balanced",
            "sidechain": {
                "target": { "kind": "master" },
                "source": { "kind": "master" },
                "threshold_db": -20.0,
                "ratio": 4.0,
                "attack_ms": 5.0,
                "release_ms": 100.0,
                "knee_db": 3.0,
                "wet_mix": 1.0
            }
        }),
    );
    assert_eq!(self_loop["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(host.bus().revision().get(), rev0);

    let bad_ceiling = rpc_call_tool(
        &mut host,
        5,
        "daw_mastering_apply_preset",
        json!({
            "expected_revision": rev0,
            "preset": "warm_tape",
            "limiter": {
                "true_peak_ceiling_dbtp": -0.2,
                "release_ms": 80.0,
                "lookahead_ms": 3.0,
                "target_lufs": -12.0
            }
        }),
    );
    assert_eq!(bad_ceiling["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(host.bus().revision().get(), rev0);

    let bad_macro = rpc_call_tool(
        &mut host,
        6,
        "daw_mastering_configure_macros",
        json!({
            "expected_revision": rev0,
            "initialize_empty": true,
            "values": [{ "slot_index": 8, "value": 0.5 }]
        }),
    );
    assert_eq!(bad_macro["error"]["code"], ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(host.bus().revision().get(), rev0);

    let after_errors = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        7,
        "daw_sampler_mastering_read",
        json!({}),
    ));
    assert_eq!(after_errors, baseline_read);

    let _ = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        8,
        "daw_freeze_track",
        json!({ "track_id": track_id, "sample_rate_hz": 22050, "tail_seconds": 0.15 }),
    ));
    let rev_frozen = host.bus().revision().get();

    let frozen_sampler = rpc_call_tool(
        &mut host,
        9,
        "daw_sampler_matrix_configure",
        json!({
            "track_id": track_id,
            "expected_revision": rev_frozen,
            "matrix": sample_matrix_json(track_id, asset_id)
        }),
    );
    assert_eq!(
        frozen_sampler["error"]["code"],
        ERR_TRACK_FROZEN_WRITE_PROTECTED
    );
    assert_eq!(
        frozen_sampler["error"]["data"]["code"],
        "track_frozen_write_protected"
    );
    assert_eq!(frozen_sampler["error"]["data"]["track_id"], track_id);

    let frozen_sidechain = rpc_call_tool(
        &mut host,
        10,
        "daw_mastering_apply_preset",
        json!({
            "expected_revision": rev_frozen,
            "preset": "streaming_balanced",
            "sidechain": external_sidechain_json(track_id)
        }),
    );
    assert_eq!(
        frozen_sidechain["error"]["code"],
        ERR_TRACK_FROZEN_WRITE_PROTECTED
    );
    assert_eq!(host.bus().revision().get(), rev_frozen);
}

#[test]
fn sampler_mastering_end_to_end_acoustic_telemetry_and_rollback_loop() {
    let (mut host, track_id, asset_id) = demo_host_with_asset();
    let baseline_rev = host.bus().revision().get();

    let cfg = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        1,
        "daw_sampler_matrix_configure",
        json!({
            "track_id": track_id,
            "expected_revision": baseline_rev,
            "matrix": sample_matrix_json(track_id, asset_id),
            "verify_acoustics": true,
            "sample_rate_hz": 44100,
            "duration_secs": 1.0,
            "seed": 11
        }),
    ));
    assert_eq!(cfg["diff"]["sampler_matrices_added"], json!([track_id]));
    assert_eq!(
        cfg["acoustic_verification"]["sampler_rendered"],
        json!(true)
    );
    assert_eq!(cfg["acoustic_verification"]["nan_or_inf_count"], json!(0));

    let rev1 = cfg["revision"].as_u64().unwrap();
    let master = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        2,
        "daw_mastering_apply_preset",
        json!({
            "expected_revision": rev1,
            "preset": "warm_tape",
            "sidechain": external_sidechain_json(track_id),
            "verify_acoustics": true,
            "sample_rate_hz": 44100,
            "duration_secs": 1.0,
            "seed": 11
        }),
    ));
    assert_eq!(master["diff"]["mastering_chain_changed"], json!(true));
    let master_verif = &master["acoustic_verification"];
    assert_eq!(master_verif["mastering_applied"], json!(true));
    assert_eq!(master_verif["sidechain_external_active"], json!(true));
    assert_eq!(master_verif["true_peak_within_ceiling"], json!(true));
    assert!(master_verif["true_peak_dbtp"].as_f64().unwrap() <= -1.0);
    assert!(
        master_verif["integrated_lufs"]
            .as_f64()
            .unwrap()
            .is_finite()
    );
    assert_eq!(master_verif["nan_or_inf_count"], json!(0));
    assert!(master_verif["dc_offset_abs"].as_f64().unwrap() < 0.01);
    assert!(
        master_verif["compressor_peak_gain_reduction_db"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    assert!(master_verif["sidechain_ducking_delta_db"].as_f64().unwrap() < 0.0);

    let rev2 = master["revision"].as_u64().unwrap();
    let macros = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        3,
        "daw_mastering_configure_macros",
        json!({
            "expected_revision": rev2,
            "initialize_empty": true,
            "values": [
                { "slot_index": 0, "value": 0.7 },
                { "slot_index": 2, "value": 0.4 },
                { "slot_index": 5, "value": 0.6 }
            ]
        }),
    ));
    assert!(
        !macros["diff"]["macro_slots_changed"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let standalone = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        4,
        "daw_sampler_mastering_verify_acoustics",
        json!({
            "track_id": track_id,
            "sample_rate_hz": 44100,
            "duration_secs": 1.0,
            "seed": 11,
            "trigger_notes": [
                { "frame": 0, "key": 36, "velocity": 120, "duration_frames": 4096 },
                { "frame": 4410, "key": 46, "velocity": 100, "duration_frames": 8192 },
                { "frame": 8820, "key": 42, "velocity": 110, "duration_frames": 2048 }
            ]
        }),
    ));
    assert_eq!(standalone["sampler_rendered"], json!(true));
    assert_eq!(standalone["mastering_applied"], json!(true));
    assert_eq!(standalone["true_peak_within_ceiling"], json!(true));
    assert_eq!(standalone["nan_or_inf_count"], json!(0));
    assert!(standalone["verdict"].is_object());
    assert!(standalone["export_summary"].is_object());

    let rev3 = macros["revision"].as_u64().unwrap();
    let rolled = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        5,
        "daw_sampler_mastering_rollback",
        json!({
            "expected_revision": rev3,
            "target_revision": baseline_rev,
            "label": "Rollback sampler and mastering to baseline"
        }),
    ));
    assert_eq!(rolled["restored_from_revision"], json!(baseline_rev));
    assert_eq!(
        rolled["diff"]["sampler_matrices_removed"],
        json!([track_id])
    );
    assert_eq!(rolled["diff"]["mastering_chain_changed"], json!(true));

    let restored = unwrap_tool_payload(&rpc_call_tool(
        &mut host,
        6,
        "daw_sampler_mastering_read",
        json!({}),
    ));
    assert!(restored["sampler_matrices"].as_array().unwrap().is_empty());
    assert!(restored["mastering_chain"].is_null());
    assert!(restored["macro_bank"].is_null());
}
