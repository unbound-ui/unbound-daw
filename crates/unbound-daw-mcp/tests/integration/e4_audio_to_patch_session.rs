use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use unbound_daw_core::audio_to_patch::{AudioToPatchSessionSnapshot, AudioToPatchStage};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::patch::ParamKey;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    DspNodeRegistry, NODE_KIND_FX_SVF_FILTER, OfflineRenderConfig, OfflineRenderer, RenderSeed,
    WavFormat, build_demo_project,
};
use unbound_daw_mcp::tools::optimize::RESOURCE_AUDIO_TO_PATCH_SESSION;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_PREVIEW_SESSION_CONFLICT, ERR_TELEMETRY_RENDER_INVALID,
    JSONRPC_INVALID_PARAMS, McpSessionHost, TargetAcousticFeatures, run_stdio_loop,
};

static SESSION_WAV_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_wav_path(tag: &str) -> PathBuf {
    let seq = SESSION_WAV_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("unbound_daw_e4_session_{tag}_{pid}_{seq}.wav"))
}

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

fn read_cutoff_hz(
    project: &unbound_daw_core::model::Project,
    track_id: TrackId,
    node_id: PatchNodeId,
) -> f64 {
    let key = ParamKey::new("cutoff_hz").unwrap();
    match project
        .tracks
        .get(&track_id)
        .unwrap()
        .patch
        .nodes
        .get(&node_id)
        .unwrap()
        .params
        .get(&key)
        .unwrap()
    {
        unbound_daw_core::patch::ParamValue::Float(v) => v.get(),
        other => panic!("expected float cutoff_hz, got {other:?}"),
    }
}

fn send_stdio_request(host: &mut McpSessionHost, payload: Value) -> Value {
    let line = format!("{payload}\n");
    let mut output = Vec::new();
    let processed = run_stdio_loop(host, Cursor::new(line.as_bytes()), &mut output).unwrap();
    assert_eq!(processed, 1);
    let text = std::str::from_utf8(&output).unwrap().trim();
    serde_json::from_str(text).unwrap()
}

fn write_silent_pcm16_wav(path: &Path, sample_rate: u32, frames: u32) {
    let data_bytes = frames * 2;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;
    let mut bytes = Vec::with_capacity((44 + data_bytes) as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&riff_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    bytes.resize((44 + data_bytes) as usize, 0u8);
    fs::write(path, bytes).unwrap();
}

#[test]
fn wav_session_step_preview_apply_and_rollback_roundtrip() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    host.call_tool(
        "daw_set_track_mix",
        json!({ "track_id": track_id.get(), "solo": true }),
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

    let ref_wav = temp_wav_path("ref_target");
    let registry = DspNodeRegistry::new();
    let render_cfg = OfflineRenderConfig {
        sample_rate: SampleRate::new(48_000).unwrap(),
        seed: RenderSeed::new(77),
        start: SampleFrame::new(0),
        end: SampleFrame::new(24_000),
        format: WavFormat::Float32,
    };
    OfflineRenderer::render_to_wav(&host.bus().snapshot(), render_cfg, &ref_wav, &registry)
        .unwrap();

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

    let started = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "reference_wav_path": ref_wav.to_string_lossy(),
                "sample_rate_hz": 48000,
                "render_seed": 77,
                "optimizer_seed": 42,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 10,
                "target_distance_threshold": 0.2,
                "patience": 5,
                "rollback_on_non_convergence": false,
                "run_immediately": false,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();
    let _ = fs::remove_file(&ref_wav);

    let mut snap: AudioToPatchSessionSnapshot = serde_json::from_value(started).unwrap();
    assert_eq!(snap.stage, AudioToPatchStage::Optimizing);
    assert!(snap.reference.is_some());
    assert_eq!(snap.progress.completed_iterations, 0);

    let mut prev_best = f64::INFINITY;
    while snap.stage == AudioToPatchStage::Optimizing {
        let stepped = host
            .call_tool(
                "daw_audio_to_patch_step",
                json!({
                    "session_id": snap.session_id.get(),
                    "max_steps": 3
                }),
            )
            .unwrap();
        snap = serde_json::from_value(stepped).unwrap();
        if let Some(best_d) = snap.progress.best_distance {
            assert!(best_d <= prev_best + 1e-12);
            prev_best = best_d;
        }
    }

    assert_eq!(snap.stage, AudioToPatchStage::ReadyForReview);
    assert!(!snap.candidates.is_empty());
    assert!(snap.candidates.len() <= 3);
    let best = snap.best_candidate.as_ref().unwrap();
    assert!((0.0..=1.0).contains(&best.confidence));
    assert!(best.feasible);

    let res_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "read-a2p-res",
            "method": "resources/read",
            "params": { "uri": RESOURCE_AUDIO_TO_PATCH_SESSION }
        }),
    );
    assert!(res_resp["error"].is_null());
    let res_text = res_resp["result"]["contents"][0]["text"].as_str().unwrap();
    let res_json: Value = serde_json::from_str(res_text).unwrap();
    assert_eq!(res_json["available"], true);
    assert_eq!(res_json["session"]["session_id"], snap.session_id.get());

    let orig_prev = host
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap.session_id.get(),
                "preview_mode": "original_patch",
                "candidate_index": 0
            }),
        )
        .unwrap();
    assert_eq!(orig_prev["snapshot"]["stage"], "previewing_candidate");
    assert_eq!(orig_prev["snapshot"]["preview_mode"], "original_patch");
    assert!(
        (read_cutoff_hz(&host.active_audio_snapshot(), track_id, filter_node_id) - 10000.0).abs()
            < 1e-3
    );

    let cand_prev = host
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap.session_id.get(),
                "preview_mode": "candidate_patch",
                "candidate_index": 0
            }),
        )
        .unwrap();
    assert_eq!(cand_prev["snapshot"]["preview_mode"], "candidate_patch");

    let ref_prev = host
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap.session_id.get(),
                "preview_mode": "reference_audio",
                "candidate_index": 0
            }),
        )
        .unwrap();
    assert_eq!(ref_prev["snapshot"]["preview_mode"], "reference_audio");

    let applied = host
        .call_tool(
            "daw_audio_to_patch_apply",
            json!({
                "session_id": snap.session_id.get(),
                "candidate_index": 0,
                "expected_revision": rev_before.get()
            }),
        )
        .unwrap();
    assert_eq!(applied["snapshot"]["stage"], "applied");
    assert!(host.active_preview().is_none());

    let rolled = host
        .call_tool(
            "daw_audio_to_patch_rollback",
            json!({ "session_id": snap.session_id.get() }),
        )
        .unwrap();
    assert_eq!(rolled["snapshot"]["stage"], "rolled_back");
    assert!(
        (read_cutoff_hz(&host.bus().snapshot(), track_id, filter_node_id) - 10000.0).abs() < 1e-3
    );
}

#[test]
fn concurrency_conflict_returns_32001_and_active_session_exclusion_returns_32004() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let started = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "target_features": { "spectral_centroid_hz": 1200.0 },
                "sample_rate_hz": 48000,
                "render_seed": 7,
                "optimizer_seed": 11,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 6,
                "rollback_on_non_convergence": false,
                "run_immediately": true,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();
    let snap: AudioToPatchSessionSnapshot = serde_json::from_value(started).unwrap();
    assert_eq!(snap.stage, AudioToPatchStage::ReadyForReview);

    let ref_err = host
        .call_tool(
            "daw_audio_to_patch_preview",
            json!({
                "session_id": snap.session_id.get(),
                "preview_mode": "reference_audio"
            }),
        )
        .unwrap_err();
    assert_eq!(ref_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let dup_err = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "target_features": { "integrated_lufs": -14.0 },
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap_err();
    assert_eq!(dup_err.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    host.call_tool(
        "daw_set_track_mix",
        json!({ "track_id": track_id.get(), "gain_db": -3.0 }),
    )
    .unwrap();

    let conflict_resp = send_stdio_request(
        &mut host,
        json!({
            "jsonrpc": "2.0",
            "id": "apply-conflict",
            "method": "tools/call",
            "params": {
                "name": "daw_audio_to_patch_apply",
                "arguments": {
                    "session_id": snap.session_id.get()
                }
            }
        }),
    );
    assert_eq!(conflict_resp["error"]["code"], ERR_BASE_REVISION_CONFLICT);
    assert!(conflict_resp["error"]["data"]["conflict"].is_object());

    let rev_after_external = host.bus().revision();
    let rolled = host
        .call_tool(
            "daw_audio_to_patch_rollback",
            json!({ "session_id": snap.session_id.get() }),
        )
        .unwrap();
    assert_eq!(rolled["snapshot"]["stage"], "rolled_back");
    assert_eq!(host.bus().revision(), rev_after_external);
    assert!(host.active_preview().is_none());

    let post_rollback_err = host
        .call_tool(
            "daw_audio_to_patch_apply",
            json!({ "session_id": snap.session_id.get() }),
        )
        .unwrap_err();
    assert_eq!(post_rollback_err.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);
}

#[test]
fn invalid_wav_fails_with_32005_and_non_converged_session_has_zero_pollution() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    let both_err = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "reference_wav_path": "dummy.wav",
                "target_features": { "integrated_lufs": -14.0 },
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap_err();
    assert_eq!(both_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let neither_err = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap_err();
    assert_eq!(neither_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let silent_path = temp_wav_path("silent_mcp");
    write_silent_pcm16_wav(&silent_path, 48_000, 9_600);
    let silent_err = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "reference_wav_path": silent_path.to_string_lossy(),
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap_err();
    let _ = fs::remove_file(&silent_path);
    assert_eq!(silent_err.rpc_code(), ERR_TELEMETRY_RENDER_INVALID);

    let status = host
        .call_tool("daw_audio_to_patch_status", json!({}))
        .unwrap();
    assert_eq!(status["available"], true);
    assert_eq!(status["session"]["stage"], "failed");
    assert!(status["session"]["error_code"].is_string());

    let rev_before = host.bus().revision();
    let next_id_before = host.bus().snapshot().id_allocator.peek_next();
    let undo_before = host.bus().undo_depth();

    let non_conv = host
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "target_features": {
                    "spectral_centroid_hz": 19900.0,
                    "integrated_lufs": -0.1
                },
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 4,
                "target_distance_threshold": 0.0001,
                "rollback_on_non_convergence": true,
                "run_immediately": true,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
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
}

#[test]
fn stepped_and_immediate_sessions_with_same_seed_are_byte_identical() {
    let mut host_a = demo_host();
    let mut host_b = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host_a);

    let target = TargetAcousticFeatures {
        spectral_centroid_hz: Some(1400.0),
        ..Default::default()
    };

    let immediate = host_a
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "target_features": target,
                "sample_rate_hz": 48000,
                "render_seed": 314,
                "optimizer_seed": 2718,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 8,
                "rollback_on_non_convergence": false,
                "run_immediately": true,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();

    let mut stepped = host_b
        .call_tool(
            "daw_audio_to_patch_start",
            json!({
                "track_id": track_id.get(),
                "node_ids": [filter_node_id.get()],
                "param_keys": ["cutoff_hz"],
                "target_features": target,
                "sample_rate_hz": 48000,
                "render_seed": 314,
                "optimizer_seed": 2718,
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 8,
                "rollback_on_non_convergence": false,
                "run_immediately": false,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 1.0
                }
            }),
        )
        .unwrap();

    while stepped["stage"] == "optimizing" {
        stepped = host_b
            .call_tool("daw_audio_to_patch_step", json!({ "max_steps": 2 }))
            .unwrap();
    }

    assert_eq!(
        serde_json::to_string(&immediate["candidates"]).unwrap(),
        serde_json::to_string(&stepped["candidates"]).unwrap()
    );
    assert_eq!(
        serde_json::to_string(&immediate["progress"]).unwrap(),
        serde_json::to_string(&stepped["progress"]).unwrap()
    );
}
