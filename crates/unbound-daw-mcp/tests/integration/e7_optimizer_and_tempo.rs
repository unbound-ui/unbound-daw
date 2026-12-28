use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleRate, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};
use unbound_daw_dsp::{DspNodeRegistry, RenderSeed, build_demo_project};
use unbound_daw_mcp::{
    AcousticGatePolicy, ERR_BASE_REVISION_CONFLICT, ERR_ENTITY_OR_ID, ERR_MODEL_OR_PATCH_INVARIANT,
    FeatureWeights, JSONRPC_INVALID_PARAMS, McpSessionHost, OptimizationConfig,
    TargetAcousticFeatures, all_tool_descriptors, run_audio_to_patch_optimization,
};

fn build_demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn host_with_audio_clip() -> (McpSessionHost, TrackId, AudioClipId) {
    let mut host = build_demo_host();
    let track_id = *host.bus().snapshot().tracks.keys().next().unwrap();
    let asset_id = AudioAssetId::new(1);
    let clip_id = AudioClipId::new(1);
    let asset = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new("Loop Stem").unwrap(),
        relative_path: "assets/loop.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0x1234_5678_9abc_def0,
        extra_fields: BTreeMap::new(),
    };
    let clip = AudioClip {
        id: clip_id,
        asset_id,
        name: NonEmptyString::new("Audio Loop 1").unwrap(),
        start: Tick::new(0),
        duration: TickDuration::new(3_840).unwrap(),
        source_offset_frames: 0,
        gain_db: unbound_daw_core::model::GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: AudioStretchMode::Off,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
        extra_fields: BTreeMap::new(),
    };
    let base = host.bus().snapshot();
    let mut alloc = base.id_allocator.clone();
    let tx_id = alloc.allocate_transaction().unwrap();
    let tx = Transaction {
        id: tx_id,
        actor: Actor::Human,
        label: NonEmptyString::new("Seed audio clip").unwrap(),
        commands: vec![
            Command::RegisterAudioAsset { asset },
            Command::AddAudioClip { track_id, clip },
        ],
    };
    let registry = host.registry().clone();
    host.bus_mut().dispatch(tx, &registry).unwrap();
    (host, track_id, clip_id)
}

#[test]
fn e7_all_eleven_tools_registered_in_schema() {
    let names: Vec<String> = all_tool_descriptors().into_iter().map(|d| d.name).collect();
    for expected in [
        "daw_tempo_map_get",
        "daw_tempo_map_set_points",
        "daw_time_signature_set_points",
        "daw_clip_set_stretch_mode",
        "daw_reference_analyze_profile",
        "daw_arrangement_propose_plan",
        "daw_mastering_propose_chain",
        "daw_arrangement_preview_ab",
        "daw_mastering_preview_ab",
        "daw_proposal_commit",
        "daw_proposal_rollback",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "missing tool descriptor: {expected}"
        );
    }
}

#[test]
fn e7_optimizer_split_preserves_deterministic_outcome() {
    let project: Arc<Project> = build_demo_project().unwrap();
    let track_id = *project.tracks.keys().next().unwrap();
    let registry = DspNodeRegistry::new();
    let config = OptimizationConfig {
        track_id,
        node_ids: None,
        param_keys: None,
        target_features: TargetAcousticFeatures {
            integrated_lufs: Some(-16.0),
            ..TargetAcousticFeatures::default()
        },
        weights: FeatureWeights::default(),
        sample_rate: SampleRate::new(24_000).unwrap(),
        render_seed: RenderSeed::new(7),
        optimizer_seed: 42,
        tick_range: TickRange::new(Tick::new(0), Tick::new(960)).unwrap(),
        max_iterations: 4,
        max_total_render_secs: 30.0,
        target_distance_threshold: 0.01,
        patience: 2,
        policy: AcousticGatePolicy::default(),
    };

    let run_a = run_audio_to_patch_optimization(&project, &config, &registry).unwrap();
    let run_b = run_audio_to_patch_optimization(&project, &config, &registry).unwrap();
    assert_eq!(run_a, run_b);
    assert!(run_a.evaluations >= 1);
}

#[test]
fn e7_tempo_map_get_set_points_undo_redo_and_errors() {
    let mut host = build_demo_host();

    let initial = host
        .call_tool("daw_tempo_map_get", json!({ "query_ticks": [0, 3840] }))
        .unwrap();
    assert_eq!(initial["is_constant"], true);
    assert_eq!(initial["queries"].as_array().unwrap().len(), 2);
    assert_eq!(initial["queries"][0]["bpm"], 120.0);

    let set_resp = host
        .call_tool(
            "daw_tempo_map_set_points",
            json!({
                "expected_revision": 0,
                "label": "Add linear accelerando",
                "ops": [
                    { "op": "upsert_point", "tick": 0, "bpm_milli": 120000, "curve": "linear" },
                    { "op": "upsert_point", "tick": 3840, "bpm_milli": 140000, "curve": "step" }
                ]
            }),
        )
        .unwrap();
    assert_eq!(set_resp["mode"], "commit");
    assert_eq!(set_resp["summary"]["tempo_point_count"], 2);
    assert_eq!(set_resp["summary"]["max_bpm_milli"], 140_000);

    let mid = host
        .call_tool("daw_tempo_map_get", json!({ "query_ticks": [1920] }))
        .unwrap();
    assert_eq!(mid["is_constant"], false);
    let mid_bpm = mid["queries"][0]["bpm"].as_f64().unwrap();
    assert!((mid_bpm - 130.0).abs() < 1e-6);

    let stale_err = host
        .call_tool(
            "daw_tempo_map_set_points",
            json!({
                "expected_revision": 0,
                "ops": [{ "op": "upsert_point", "tick": 7680, "bpm_milli": 128000 }]
            }),
        )
        .unwrap_err();
    assert_eq!(stale_err.rpc_code(), ERR_BASE_REVISION_CONFLICT);

    let oob_err = host
        .call_tool(
            "daw_tempo_map_set_points",
            json!({
                "ops": [{ "op": "upsert_point", "tick": 3840, "bpm_milli": 350000 }]
            }),
        )
        .unwrap_err();
    assert_eq!(oob_err.rpc_code(), ERR_MODEL_OR_PATCH_INVARIANT);

    let remove_zero_err = host
        .call_tool(
            "daw_tempo_map_set_points",
            json!({
                "ops": [{ "op": "remove_point", "tick": 0 }]
            }),
        )
        .unwrap_err();
    assert_eq!(remove_zero_err.rpc_code(), ERR_MODEL_OR_PATCH_INVARIANT);

    let empty_err = host
        .call_tool("daw_tempo_map_set_points", json!({ "ops": [] }))
        .unwrap_err();
    assert_eq!(empty_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    host.call_tool("daw_history_undo", json!({})).unwrap();
    let after_undo = host.call_tool("daw_tempo_map_get", json!({})).unwrap();
    assert_eq!(after_undo["is_constant"], true);
    assert_eq!(after_undo["tempo_points"].as_array().unwrap().len(), 1);

    host.call_tool("daw_history_redo", json!({})).unwrap();
    let after_redo = host.call_tool("daw_tempo_map_get", json!({})).unwrap();
    assert_eq!(after_redo["tempo_points"].as_array().unwrap().len(), 2);
}

#[test]
fn e7_time_signature_set_points_alignment_and_thirty_second() {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("TS Test").unwrap(), timebase);
    let mut host = McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap();

    let ok_resp = host
        .call_tool(
            "daw_time_signature_set_points",
            json!({
                "expected_revision": 0,
                "ops": [
                    {
                        "op": "upsert_at_bar",
                        "bar": 3,
                        "time_signature": { "numerator": 7, "beat_unit": "thirty_second" }
                    }
                ]
            }),
        )
        .unwrap();
    assert_eq!(ok_resp["summary"]["time_signature_count"], 2);
    let ts_points = ok_resp["time_signature_points"].as_array().unwrap();
    assert_eq!(ts_points[1]["bar"], 3);
    assert_eq!(ts_points[1]["numerator"], 7);

    let unaligned_err = host
        .call_tool(
            "daw_time_signature_set_points",
            json!({
                "ops": [
                    {
                        "op": "upsert_point",
                        "tick": 960,
                        "time_signature": { "numerator": 3, "beat_unit": "quarter" }
                    }
                ]
            }),
        )
        .unwrap_err();
    assert_eq!(unaligned_err.rpc_code(), ERR_MODEL_OR_PATCH_INVARIANT);
}

#[test]
fn e7_clip_set_stretch_mode_and_validation() {
    let (mut host, track_id, clip_id) = host_with_audio_clip();
    let rev = host.bus().revision().get();

    let resp = host
        .call_tool(
            "daw_clip_set_stretch_mode",
            json!({
                "track_id": track_id.get(),
                "clip_id": clip_id.get(),
                "stretch_mode": "transient_phase_vocoder",
                "stretch_ratio_milli": 1250,
                "source_bpm_milli": 128000,
                "expected_revision": rev
            }),
        )
        .unwrap();
    assert_eq!(resp["clip"]["stretch_mode"], "transient_phase_vocoder");
    assert_eq!(resp["clip"]["stretch_ratio_milli"], 1250);
    assert_eq!(resp["clip"]["source_bpm_milli"], 128_000);

    let bad_ratio = host
        .call_tool(
            "daw_clip_set_stretch_mode",
            json!({
                "track_id": track_id.get(),
                "clip_id": clip_id.get(),
                "stretch_mode": "wsola",
                "stretch_ratio_milli": 400
            }),
        )
        .unwrap_err();
    assert_eq!(bad_ratio.rpc_code(), ERR_MODEL_OR_PATCH_INVARIANT);

    let missing_clip = host
        .call_tool(
            "daw_clip_set_stretch_mode",
            json!({
                "track_id": track_id.get(),
                "clip_id": 999,
                "stretch_mode": "off"
            }),
        )
        .unwrap_err();
    assert_eq!(missing_clip.rpc_code(), ERR_ENTITY_OR_ID);

    host.call_tool("daw_history_undo", json!({})).unwrap();
    let snapshot = host.bus().snapshot();
    let restored = &snapshot.tracks[&track_id].audio_clips[&clip_id];
    assert_eq!(restored.stretch_mode, AudioStretchMode::Off);
    assert_eq!(restored.stretch_ratio_milli, StretchRatioMilli::UNITY);
}
