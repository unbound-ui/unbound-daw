use std::collections::BTreeMap;

use serde_json::json;
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchEdgeId, PatchNodeId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::{
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_POLY, PORT_AUDIO_IN, PORT_AUDIO_OUT,
};
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_MODEL_OR_PATCH_INVARIANT, McpSessionHost,
    RESOURCE_DSP_REGISTRY, RESOURCE_PREVIEW_STATUS, RESOURCE_PROJECT_HISTORY,
    RESOURCE_PROJECT_SNAPSHOT, RESOURCE_PROJECT_TRACKS, RESOURCE_TELEMETRY_LAST_REPORT,
};

fn empty_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Tx Test").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn synth_plus_filter_patch() -> PatchGraph {
    let synth_id = PatchNodeId::new(100);
    let filter_id = PatchNodeId::new(101);
    let output_id = PatchNodeId::new(102);

    let mut filter_params = BTreeMap::new();
    filter_params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(2400.0).unwrap()),
    );

    let output_node = PatchNode {
        id: output_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let mut graph = PatchGraph::new(output_node);
    graph.nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_POLY).unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        filter_id,
        PatchNode {
            id: filter_id,
            kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER).unwrap(),
            bypass: false,
            params: filter_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        PatchEdgeId::new(200),
        PatchEdge {
            id: PatchEdgeId::new(200),
            from: PortRef {
                node_id: synth_id,
                port: PortName::new(PORT_AUDIO_OUT).unwrap(),
            },
            to: PortRef {
                node_id: filter_id,
                port: PortName::new(PORT_AUDIO_IN).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        PatchEdgeId::new(201),
        PatchEdge {
            id: PatchEdgeId::new(201),
            from: PortRef {
                node_id: filter_id,
                port: PortName::new(PORT_AUDIO_OUT).unwrap(),
            },
            to: PortRef {
                node_id: output_id,
                port: PortName::new(PORT_AUDIO_IN).unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph
}

#[test]
fn all_six_resources_and_query_tools_are_readable() {
    let mut host = empty_host();

    for uri in [
        RESOURCE_PROJECT_SNAPSHOT,
        RESOURCE_PROJECT_TRACKS,
        RESOURCE_PROJECT_HISTORY,
        RESOURCE_DSP_REGISTRY,
        RESOURCE_PREVIEW_STATUS,
        RESOURCE_TELEMETRY_LAST_REPORT,
    ] {
        let value = host.read_resource(uri).unwrap();
        assert!(value.is_object());
    }

    let snap = host
        .call_tool("daw_get_project_snapshot", json!({}))
        .unwrap();
    assert_eq!(snap["revision"], 0);

    let tracks = host.call_tool("daw_list_tracks", json!({})).unwrap();
    assert_eq!(tracks["track_count"], 0);

    let nodes = host.call_tool("daw_list_dsp_nodes", json!({})).unwrap();
    assert!(nodes["node_count"].as_u64().unwrap() >= 6);

    let history = host.call_tool("daw_get_history", json!({})).unwrap();
    assert_eq!(history["undo_depth"], 0);
}

#[test]
fn track_clip_note_and_patch_tools_work_end_to_end() {
    let mut host = empty_host();

    let created_track = host
        .call_tool(
            "daw_upsert_track",
            json!({
                "name": "Lead Synth",
                "gain_db": -3.0,
                "pan": -0.25,
                "color_index": 2
            }),
        )
        .unwrap();
    assert_eq!(created_track["created"], true);
    let track_id = created_track["track_id"].as_u64().unwrap();

    let patch = synth_plus_filter_patch();
    host.call_tool(
        "daw_replace_track_patch",
        json!({
            "track_id": track_id,
            "patch": patch
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_patch_param",
        json!({
            "track_id": track_id,
            "node_id": 101,
            "key": "cutoff_hz",
            "value": { "type": "float", "value": 1200.0 }
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_patch_bypass",
        json!({
            "track_id": track_id,
            "node_id": 101,
            "bypass": true
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_track_mix",
        json!({
            "track_id": track_id,
            "mute": false,
            "solo": true,
            "gain_db": -1.5,
            "pan": 0.1
        }),
    )
    .unwrap();

    let clip_res = host
        .call_tool(
            "daw_upsert_midi_clip",
            json!({
                "track_id": track_id,
                "name": "Verse Hook",
                "start": 0,
                "duration": 3840
            }),
        )
        .unwrap();
    let clip_id = clip_res["clip_id"].as_u64().unwrap();

    let notes_res = host
        .call_tool(
            "daw_edit_midi_notes",
            json!({
                "track_id": track_id,
                "clip_id": clip_id,
                "add": [
                    { "start_offset": 0, "duration": 960, "pitch": 60, "velocity": 100 },
                    { "start_offset": 960, "duration": 960, "pitch": 64, "velocity": 95 }
                ]
            }),
        )
        .unwrap();
    let allocated = notes_res["allocated_note_ids"].as_array().unwrap();
    assert_eq!(allocated.len(), 2);
    let first_note_id = allocated[0].as_u64().unwrap();

    host.call_tool(
        "daw_edit_midi_notes",
        json!({
            "track_id": track_id,
            "clip_id": clip_id,
            "update": [
                { "id": first_note_id, "start_offset": 0, "duration": 480, "pitch": 67, "velocity": 110 }
            ]
        }),
    )
    .unwrap();

    let detail = host
        .call_tool("daw_get_track_detail", json!({ "track_id": track_id }))
        .unwrap();
    assert_eq!(detail["track"]["solo"], true);
    let clip_key = clip_id.to_string();
    let note_key = first_note_id.to_string();
    assert_eq!(
        detail["track"]["clips"][&clip_key]["notes"][&note_key]["pitch"],
        67
    );

    host.call_tool(
        "daw_remove_midi_clip",
        json!({ "track_id": track_id, "clip_id": clip_id }),
    )
    .unwrap();
    host.call_tool("daw_remove_track", json!({ "track_id": track_id }))
        .unwrap();

    let tracks = host.call_tool("daw_list_tracks", json!({})).unwrap();
    assert_eq!(tracks["track_count"], 0);
}

#[test]
fn atomic_transaction_rolls_back_with_zero_side_effects_on_invariant_failure() {
    let mut host = empty_host();
    let created = host
        .call_tool(
            "daw_upsert_track",
            json!({
                "name": "Atomic Track",
                "patch": synth_plus_filter_patch()
            }),
        )
        .unwrap();
    let track_id = created["track_id"].as_u64().unwrap();

    let before_rev = host.bus().revision();
    let before_next_id = host.bus().snapshot().id_allocator.peek_next();

    let err = host
        .call_tool(
            "daw_apply_transaction",
            json!({
                "label": "Batch with invalid cutoff",
                "expected_revision": before_rev.get(),
                "commands": [
                    {
                        "type": "set_track_params",
                        "track_id": track_id,
                        "name": "Should Not Persist",
                        "mute": null,
                        "solo": null,
                        "gain_db": null,
                        "pan": null
                    },
                    {
                        "type": "set_patch_node_param",
                        "track_id": track_id,
                        "node_id": 101,
                        "key": "cutoff_hz",
                        "value": { "type": "float", "value": 999999.0 }
                    }
                ]
            }),
        )
        .unwrap_err();

    assert_eq!(err.rpc_code(), ERR_MODEL_OR_PATCH_INVARIANT);
    assert_eq!(host.bus().revision(), before_rev);
    assert_eq!(
        host.bus().snapshot().id_allocator.peek_next(),
        before_next_id
    );
    assert_eq!(
        host.bus()
            .snapshot()
            .tracks
            .get(&unbound_daw_core::id::TrackId::new(track_id))
            .unwrap()
            .name
            .as_str(),
        "Atomic Track"
    );

    let conflict = host
        .call_tool(
            "daw_apply_transaction",
            json!({
                "label": "Stale revision",
                "expected_revision": before_rev.get() + 99,
                "commands": [
                    {
                        "type": "rename_project",
                        "name": "Stale"
                    }
                ]
            }),
        )
        .unwrap_err();
    assert_eq!(conflict.rpc_code(), ERR_BASE_REVISION_CONFLICT);
}
