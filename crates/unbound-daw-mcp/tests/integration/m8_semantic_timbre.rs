use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_dsp::registry::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_LEAD, PORT_AUDIO_IN,
    PORT_AUDIO_OUT,
};
use unbound_daw_mcp::{
    ERR_TRACK_FROZEN_WRITE_PROTECTED, McpSessionHost, all_tool_descriptors,
    build_daw_mcp_capability_registry,
};

fn build_rich_timbre_host() -> (McpSessionHost, u64) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(
        NonEmptyString::new("M8 Semantic Timbre Project").unwrap(),
        timebase,
    );

    let track_id = TrackId::new(1).unwrap();
    let n_synth = PatchNodeId::new(1).unwrap();
    let n_eq = PatchNodeId::new(2).unwrap();
    let n_comp = PatchNodeId::new(3).unwrap();
    let n_imager = PatchNodeId::new(4).unwrap();
    let n_reverb = PatchNodeId::new(5).unwrap();
    let n_out = PatchNodeId::new(6).unwrap();

    let mut synth_params = BTreeMap::new();
    synth_params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(1600.0).unwrap()),
    );
    synth_params.insert(
        ParamKey::new("drive").unwrap(),
        ParamValue::Float(FiniteF64::new(2.0).unwrap()),
    );

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_gain_db").unwrap(),
        ParamValue::Float(FiniteF64::new(0.0).unwrap()),
    );
    eq_params.insert(
        ParamKey::new("high_gain_db").unwrap(),
        ParamValue::Float(FiniteF64::new(0.0).unwrap()),
    );

    let mut imager_params = BTreeMap::new();
    imager_params.insert(
        ParamKey::new("width").unwrap(),
        ParamValue::Float(FiniteF64::new(1.0).unwrap()),
    );

    let mut reverb_params = BTreeMap::new();
    reverb_params.insert(
        ParamKey::new("mix").unwrap(),
        ParamValue::Float(FiniteF64::new(0.2).unwrap()),
    );

    let mut out_params = BTreeMap::new();
    out_params.insert(
        ParamKey::new("gain_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-6.0).unwrap()),
    );

    let out_node = PatchNode {
        id: n_out,
        kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
        bypass: false,
        params: out_params,
        extra_fields: BTreeMap::new(),
    };
    let mut patch = PatchGraph::new(out_node);
    for (id, kind, params) in [
        (n_synth, NODE_KIND_SYNTH_LEAD, synth_params),
        (n_eq, NODE_KIND_FX_PARAMETRIC_EQ, eq_params),
        (n_comp, NODE_KIND_FX_COMPRESSOR, BTreeMap::new()),
        (n_imager, NODE_KIND_FX_STEREO_IMAGER, imager_params),
        (n_reverb, NODE_KIND_FX_REVERB, reverb_params),
    ] {
        patch.nodes.insert(
            id,
            PatchNode {
                id,
                kind: NodeKindId::new(kind).unwrap(),
                bypass: false,
                params,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let chain = [
        (1, n_synth, n_eq),
        (2, n_eq, n_comp),
        (3, n_comp, n_imager),
        (4, n_imager, n_reverb),
        (5, n_reverb, n_out),
    ];
    for (edge_num, from_id, to_id) in chain {
        let edge_id = PatchEdgeId::new(edge_num).unwrap();
        patch.edges.insert(
            edge_id,
            PatchEdge {
                id: edge_id,
                from: PortRef {
                    node_id: from_id,
                    port: PortName::new(PORT_AUDIO_OUT).unwrap(),
                },
                to: PortRef {
                    node_id: to_id,
                    port: PortName::new(PORT_AUDIO_IN).unwrap(),
                },
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let clip_id = ClipId::new(1).unwrap();
    let mut notes = BTreeMap::new();
    for (idx, (start, pitch)) in [(0_u64, 60_u8), (480, 64), (960, 67), (1440, 72)]
        .into_iter()
        .enumerate()
    {
        let note_id = NoteId::new((idx as u64) + 1).unwrap();
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(420).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(100).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Lead Riff").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(1920).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let track = Track {
        id: track_id,
        name: NonEmptyString::new("Hero Lead").unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(-3.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        patch,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);

    let host = McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap();
    (host, track_id.get())
}

fn find_change_after(resp: &Value, node_kind: &str, param_id: &str) -> f64 {
    resp["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["node_kind"] == node_kind && c["param_id"] == param_id)
        .unwrap()["after"]
        .as_f64()
        .unwrap()
}

#[test]
fn semantic_timbre_tools_registered_with_expected_risk_tier_and_schema() {
    let registry = build_daw_mcp_capability_registry();

    let describe = registry.get("daw.timbre_describe_semantic").unwrap();
    assert_eq!(describe.risk, CommandRisk::ReadOnly);
    assert_eq!(describe.execution_mode, CapabilityExecutionMode::Sync);
    assert_eq!(describe.mcp_tool_name(), "daw_timbre_describe_semantic");

    let list = registry.get("daw.timbre_list_style_macros").unwrap();
    assert_eq!(list.risk, CommandRisk::ReadOnly);
    assert_eq!(list.execution_mode, CapabilityExecutionMode::Sync);
    assert_eq!(list.mcp_tool_name(), "daw_timbre_list_style_macros");

    let apply = registry.get("daw.timbre_apply_style_macro").unwrap();
    assert_eq!(apply.risk, CommandRisk::Mutating);
    assert_eq!(apply.execution_mode, CapabilityExecutionMode::Sync);
    assert_eq!(apply.mcp_tool_name(), "daw_timbre_apply_style_macro");

    let descriptors = all_tool_descriptors();
    for tool_name in [
        "daw_timbre_describe_semantic",
        "daw_timbre_list_style_macros",
        "daw_timbre_apply_style_macro",
    ] {
        let desc = descriptors.iter().find(|d| d.name == tool_name).unwrap();
        assert_eq!(desc.input_schema["additionalProperties"], json!(false));
    }
}

#[test]
fn timbre_list_style_macros_returns_bilingual_lexicon_and_filters() {
    let (mut host, _) = build_rich_timbre_host();
    let all = host
        .call_tool("daw_timbre_list_style_macros", json!({}))
        .unwrap();
    let macros = all["macros"].as_array().unwrap();
    assert_eq!(macros.len(), 12);
    assert!(macros.iter().any(|m| {
        m["id"] == "warmer"
            && m["canonical_zh"] == "更温暖"
            && m["aliases"].as_array().unwrap().iter().any(|a| a == "更暖")
    }));
    assert_eq!(all["conflict_pairs"].as_array().unwrap().len(), 6);
    assert!(all["supported_node_kinds"].as_array().unwrap().len() >= 15);

    let filtered = host
        .call_tool(
            "daw_timbre_list_style_macros",
            json!({ "filter_dimension": "brightness", "include_aliases": false }),
        )
        .unwrap();
    let bright_macros = filtered["macros"].as_array().unwrap();
    assert_eq!(bright_macros.len(), 2);
    assert!(
        bright_macros
            .iter()
            .all(|m| m["target_dimension"] == "brightness")
    );
    assert!(bright_macros.iter().all(|m| m.get("aliases").is_none()));
}

#[test]
fn timbre_describe_semantic_extracts_six_normalized_dimensions_deterministically() {
    let (mut host, track_id) = build_rich_timbre_host();
    let first = host
        .call_tool(
            "daw_timbre_describe_semantic",
            json!({ "track_id": track_id, "seed": 42 }),
        )
        .unwrap();
    let second = host
        .call_tool(
            "daw_timbre_describe_semantic",
            json!({ "track_id": track_id, "seed": 42 }),
        )
        .unwrap();
    assert_eq!(first, second);

    for dim in ["warmth", "brightness", "punch", "width", "density", "air"] {
        let val = first["dimensions"][dim].as_f64().unwrap();
        assert!(val.is_finite());
        assert!((0.0..=1.0).contains(&val));
    }
    assert_eq!(first["audition"]["audible"], json!(true));
    assert_eq!(first["audition"]["nan_inf_count"], json!(0));
    assert!(!first["summary_zh"].as_str().unwrap().is_empty());
    assert!(!first["summary_en"].as_str().unwrap().is_empty());
    assert_eq!(first["nodes"].as_array().unwrap().len(), 6);
}

#[test]
fn style_macro_mapping_is_strictly_monotonic_and_deterministic() {
    let (mut host, track_id) = build_rich_timbre_host();
    let initial_rev = host.bus().revision().get();

    let bright_lo = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更亮", "intensity": 0.2 }],
                "dry_run": true,
                "verify_acoustics": true,
                "seed": 7
            }),
        )
        .unwrap();
    let bright_lo_repeat = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "brighter", "intensity": 0.2 }],
                "dry_run": true,
                "verify_acoustics": true,
                "seed": 7
            }),
        )
        .unwrap();
    assert_eq!(bright_lo["changes"], bright_lo_repeat["changes"]);
    assert_eq!(bright_lo["verification"], bright_lo_repeat["verification"]);

    let bright_mid = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更明亮", "intensity": 0.5 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    let bright_hi = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "brighter", "intensity": 0.9 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();

    let eq_hi_lo = find_change_after(&bright_lo, NODE_KIND_FX_PARAMETRIC_EQ, "high_gain_db");
    let eq_hi_mid = find_change_after(&bright_mid, NODE_KIND_FX_PARAMETRIC_EQ, "high_gain_db");
    let eq_hi_hi = find_change_after(&bright_hi, NODE_KIND_FX_PARAMETRIC_EQ, "high_gain_db");
    assert!(eq_hi_lo < eq_hi_mid && eq_hi_mid < eq_hi_hi);

    let cut_lo = find_change_after(&bright_lo, NODE_KIND_SYNTH_LEAD, "cutoff_hz");
    let cut_mid = find_change_after(&bright_mid, NODE_KIND_SYNTH_LEAD, "cutoff_hz");
    let cut_hi = find_change_after(&bright_hi, NODE_KIND_SYNTH_LEAD, "cutoff_hz");
    assert!(cut_lo < cut_mid && cut_mid < cut_hi);

    let warm_lo = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更暖", "intensity": 0.25 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    let warm_hi = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更温暖", "intensity": 0.85 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert!(
        find_change_after(&warm_lo, NODE_KIND_FX_PARAMETRIC_EQ, "low_gain_db")
            < find_change_after(&warm_hi, NODE_KIND_FX_PARAMETRIC_EQ, "low_gain_db")
    );
    assert!(
        find_change_after(&warm_lo, NODE_KIND_SYNTH_LEAD, "cutoff_hz")
            > find_change_after(&warm_hi, NODE_KIND_SYNTH_LEAD, "cutoff_hz")
    );

    let wide_lo = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更宽", "intensity": 0.3 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    let wide_hi = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "wider", "intensity": 0.9 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert!(
        find_change_after(&wide_lo, NODE_KIND_FX_STEREO_IMAGER, "width")
            < find_change_after(&wide_hi, NODE_KIND_FX_STEREO_IMAGER, "width")
    );

    assert_eq!(host.bus().revision().get(), initial_rev);
}

#[test]
fn style_macro_conflict_detection_resolution_and_rejection() {
    let (mut host, track_id) = build_rich_timbre_host();

    let rejected = host.call_tool(
        "daw_timbre_apply_style_macro",
        json!({
            "track_id": track_id,
            "instructions": [
                { "style": "更暗", "intensity": 0.6 },
                { "style": "更亮", "intensity": 0.8 }
            ],
            "conflict_policy": "reject",
            "dry_run": true
        }),
    );
    assert!(rejected.is_err());

    let last_wins = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [
                    { "style": "更暗", "intensity": 0.6 },
                    { "style": "更亮", "intensity": 0.8 }
                ],
                "conflict_policy": "last_wins",
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert_eq!(last_wins["conflicts"].as_array().unwrap().len(), 1);
    assert_eq!(last_wins["conflicts"][0]["resolution"], json!("last_wins"));
    assert_eq!(
        last_wins["effective_instructions"][0]["macro_id"],
        json!("brighter")
    );

    let canceled = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [
                    { "style": "更暗", "intensity": 0.5 },
                    { "style": "更亮", "intensity": 0.5 }
                ],
                "conflict_policy": "cancel",
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert_eq!(
        canceled["conflicts"][0]["resolution"],
        json!("canceled_to_zero")
    );
    assert!(
        canceled["effective_instructions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(canceled["changes"].as_array().unwrap().is_empty());
}

#[test]
fn style_macro_commits_atomically_with_single_undo_and_acoustic_verification() {
    let (mut host, track_id) = build_rich_timbre_host();
    let rev_before = host.bus().revision().get();
    let snapshot_before = host.bus().snapshot();

    let applied = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [
                    { "style": "更明亮", "intensity": 0.6 },
                    { "style": "更宽广", "intensity": 0.5 }
                ],
                "dry_run": false,
                "verify_acoustics": true,
                "seed": 11
            }),
        )
        .unwrap();

    assert_eq!(applied["committed"], json!(true));
    assert_eq!(host.bus().revision().get(), rev_before + 1);
    assert!(applied["changes"].as_array().unwrap().len() >= 4);
    assert_eq!(applied["verification"]["safety_passed"], json!(true));
    assert_eq!(applied["verification"]["nan_inf_count"], json!(0));
    assert!(
        applied["verification"]["dimensions_after"]["brightness"]
            .as_f64()
            .unwrap()
            > applied["verification"]["dimensions_before"]["brightness"]
                .as_f64()
                .unwrap()
    );
    assert!(
        applied["verification"]["dimensions_after"]["width"]
            .as_f64()
            .unwrap()
            > applied["verification"]["dimensions_before"]["width"]
                .as_f64()
                .unwrap()
    );

    let _ = host.call_tool("daw_history_undo", json!({})).unwrap();
    let snapshot_after_undo = host.bus().snapshot();
    assert_eq!(
        snapshot_after_undo
            .tracks
            .get(&TrackId::new(track_id).unwrap())
            .unwrap()
            .patch,
        snapshot_before
            .tracks
            .get(&TrackId::new(track_id).unwrap())
            .unwrap()
            .patch
    );
}

#[test]
fn style_macro_respects_freeze_write_protection_and_bypassed_node_diagnostics() {
    let (mut host, track_id) = build_rich_timbre_host();

    let _ = host
        .call_tool(
            "daw_set_patch_bypass",
            json!({ "track_id": track_id, "node_id": 5, "bypass": true }),
        )
        .unwrap();

    let preview = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更空灵", "intensity": 0.5 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert!(
        preview["node_diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| { d["node_id"] == 5 && d["status"] == "bypassed" })
    );

    let _ = host
        .call_tool(
            "daw_freeze_track",
            json!({ "track_id": track_id, "sample_rate_hz": 48000, "seed": 1 }),
        )
        .unwrap();

    let blocked = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更明亮", "intensity": 0.4 }],
                "dry_run": false,
                "verify_acoustics": false
            }),
        )
        .unwrap_err();
    assert_eq!(blocked.rpc_code(), ERR_TRACK_FROZEN_WRITE_PROTECTED);

    let dry_run_on_frozen = host
        .call_tool(
            "daw_timbre_apply_style_macro",
            json!({
                "track_id": track_id,
                "instructions": [{ "style": "更明亮", "intensity": 0.4 }],
                "dry_run": true,
                "verify_acoustics": false
            }),
        )
        .unwrap();
    assert_eq!(dry_run_on_frozen["dry_run"], json!(true));
    assert_eq!(dry_run_on_frozen["committed"], json!(false));
}
