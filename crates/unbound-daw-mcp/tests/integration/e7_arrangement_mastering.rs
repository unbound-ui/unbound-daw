use std::f32::consts::TAU;

use serde_json::json;
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_dsp::build_demo_project;
use unbound_daw_mcp::{
    ERR_BASE_REVISION_CONFLICT, ERR_PREVIEW_SESSION_CONFLICT, ERR_TELEMETRY_RENDER_INVALID,
    JSONRPC_INVALID_PARAMS, McpSessionHost,
};

fn build_demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn synth_reference_pcm(sample_rate: u32, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let sr = sample_rate as f32;
    for i in 0..frames {
        let t = (i as f32) / sr;
        let bass = 0.18 * (TAU * 110.0 * t).sin();
        let mid = 0.12 * (TAU * 440.0 * t).sin();
        let high = 0.05 * (TAU * 3_520.0 * t).sin();
        let pulse = 0.7 + 0.3 * (TAU * 2.0 * t).sin();
        left.push((bass + mid + high) * pulse);
        right.push((bass + 0.95 * mid + 1.05 * high) * pulse);
    }
    (left, right)
}

#[test]
fn e7_reference_analyze_profile_is_deterministic_and_validates_input() {
    let mut host = build_demo_host();
    let (left, right) = synth_reference_pcm(24_000, 12_000);

    let first = host
        .call_tool(
            "daw_reference_analyze_profile",
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": left,
                    "right": right,
                    "sample_rate_hz": 24000
                },
                "section_bars": 2
            }),
        )
        .unwrap();
    let second = host
        .call_tool(
            "daw_reference_analyze_profile",
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": left,
                    "right": right,
                    "sample_rate_hz": 24000
                },
                "section_bars": 2
            }),
        )
        .unwrap();
    assert_eq!(first, second);
    assert!(!first["reference_hash"].as_str().unwrap().is_empty());
    assert!(!first["profile"]["sections"].as_array().unwrap().is_empty());
    assert_eq!(host.bus().revision().get(), 0);

    let empty_err = host
        .call_tool(
            "daw_reference_analyze_profile",
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": [],
                    "right": [],
                    "sample_rate_hz": 24000
                }
            }),
        )
        .unwrap_err();
    assert_eq!(empty_err.rpc_code(), JSONRPC_INVALID_PARAMS);
}

#[test]
fn e7_arrangement_propose_preview_ab_commit_and_rollback_cycle() {
    let mut host = build_demo_host();
    let (left, right) = synth_reference_pcm(24_000, 12_000);
    let ref_resp = host
        .call_tool(
            "daw_reference_analyze_profile",
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": left,
                    "right": right,
                    "sample_rate_hz": 24000
                }
            }),
        )
        .unwrap();
    let ref_hash = ref_resp["reference_hash"].as_str().unwrap().to_string();

    let track_ids: Vec<u64> = host
        .bus()
        .snapshot()
        .tracks
        .keys()
        .map(|id| id.get())
        .collect();
    let locked_id = track_ids[0];
    let snapshot_before = host.bus().snapshot();

    let prop_resp = host
        .call_tool(
            "daw_arrangement_propose_plan",
            json!({
                "reference_hash": ref_hash,
                "start_tick": 0,
                "end_tick": 960,
                "locked_track_ids": [locked_id],
                "sample_rate_hz": 24000
            }),
        )
        .unwrap();
    assert_eq!(prop_resp["status"], "draft");
    assert_eq!(host.bus().revision().get(), 0);
    assert_eq!(*host.bus().snapshot(), *snapshot_before);

    let suggestions = prop_resp["proposal"]["suggestions"].as_array().unwrap();
    for suggestion in suggestions {
        assert_ne!(suggestion["track_id"].as_u64().unwrap(), locked_id);
    }

    let proposal_id = prop_resp["proposal"]["proposal_id"].as_u64().unwrap();

    let premature_commit = host
        .call_tool(
            "daw_proposal_commit",
            json!({
                "proposal_id": proposal_id,
                "expected_revision": 0
            }),
        )
        .unwrap_err();
    assert_eq!(premature_commit.rpc_code(), ERR_TELEMETRY_RENDER_INVALID);

    let preview_resp = host
        .call_tool(
            "daw_arrangement_preview_ab",
            json!({
                "proposal_id": proposal_id,
                "sample_rate_hz": 24000,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -80.0,
                    "max_true_peak_dbtp": 0.0,
                    "min_integrated_lufs": -70.0,
                    "max_integrated_lufs": 0.0
                }
            }),
        )
        .unwrap();
    assert_eq!(preview_resp["status"], "previewed");
    assert_eq!(preview_resp["metrics"]["gate_passed"], true);
    assert_eq!(host.bus().revision().get(), 0);
    assert_eq!(*host.bus().snapshot(), *snapshot_before);

    let stale_commit = host
        .call_tool(
            "daw_proposal_commit",
            json!({
                "proposal_id": proposal_id,
                "expected_revision": 99
            }),
        )
        .unwrap_err();
    assert_eq!(stale_commit.rpc_code(), ERR_BASE_REVISION_CONFLICT);

    let commit_resp = host
        .call_tool(
            "daw_proposal_commit",
            json!({
                "proposal_id": proposal_id,
                "expected_revision": 0
            }),
        )
        .unwrap();
    assert_eq!(commit_resp["status"], "committed");
    let committed_rev = host.bus().revision().get();
    assert!(committed_rev >= 1);

    let rollback_resp = host
        .call_tool(
            "daw_proposal_rollback",
            json!({
                "proposal_id": proposal_id,
                "expected_revision": committed_rev
            }),
        )
        .unwrap();
    assert_eq!(rollback_resp["status"], "rolled_back");
    assert_eq!(rollback_resp["rolled_back_from"], "committed");
    assert_eq!(host.bus().snapshot().tracks, snapshot_before.tracks);
}

#[test]
fn e7_mastering_true_peak_ceiling_safety_preview_rollback_and_conflict() {
    let mut host = build_demo_host();
    let (left, right) = synth_reference_pcm(24_000, 12_000);
    let ref_resp = host
        .call_tool(
            "daw_reference_analyze_profile",
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": left,
                    "right": right,
                    "sample_rate_hz": 24000
                }
            }),
        )
        .unwrap();
    let ref_hash = ref_resp["reference_hash"].as_str().unwrap().to_string();

    let unsafe_ceiling_err = host
        .call_tool(
            "daw_mastering_propose_chain",
            json!({
                "reference_hash": ref_hash,
                "start_tick": 0,
                "end_tick": 960,
                "true_peak_ceiling_dbtp": -0.5,
                "sample_rate_hz": 24000
            }),
        )
        .unwrap_err();
    assert_eq!(unsafe_ceiling_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let master_prop = host
        .call_tool(
            "daw_mastering_propose_chain",
            json!({
                "reference_hash": ref_hash,
                "start_tick": 0,
                "end_tick": 960,
                "true_peak_ceiling_dbtp": -1.2,
                "sample_rate_hz": 24000
            }),
        )
        .unwrap();
    assert_eq!(master_prop["status"], "draft");
    assert_eq!(
        master_prop["proposal"]["stages"].as_array().unwrap().len(),
        3
    );
    assert_eq!(host.bus().revision().get(), 0);
    let proposal_id = master_prop["proposal"]["proposal_id"].as_u64().unwrap();

    let preview_resp = host
        .call_tool(
            "daw_mastering_preview_ab",
            json!({
                "proposal_id": proposal_id,
                "sample_rate_hz": 24000,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -80.0,
                    "max_true_peak_dbtp": 0.0,
                    "min_integrated_lufs": -70.0,
                    "max_integrated_lufs": 0.0
                }
            }),
        )
        .unwrap();
    assert_eq!(preview_resp["status"], "previewed");
    assert_eq!(preview_resp["preview_mounted"], true);
    assert_eq!(host.bus().revision().get(), 0);

    let second_prop = host
        .call_tool(
            "daw_mastering_propose_chain",
            json!({
                "reference_hash": ref_hash,
                "start_tick": 0,
                "end_tick": 960,
                "true_peak_ceiling_dbtp": -1.0,
                "sample_rate_hz": 24000
            }),
        )
        .unwrap();
    let second_id = second_prop["proposal"]["proposal_id"].as_u64().unwrap();
    let conflict_err = host
        .call_tool(
            "daw_mastering_preview_ab",
            json!({
                "proposal_id": second_id,
                "sample_rate_hz": 24000
            }),
        )
        .unwrap_err();
    assert_eq!(conflict_err.rpc_code(), ERR_PREVIEW_SESSION_CONFLICT);

    let preview_rollback = host
        .call_tool(
            "daw_proposal_rollback",
            json!({ "proposal_id": proposal_id }),
        )
        .unwrap();
    assert_eq!(preview_rollback["status"], "rolled_back");
    assert_eq!(preview_rollback["rolled_back_from"], "preview");
    assert_eq!(host.bus().revision().get(), 0);
    assert!(host.active_preview().is_none());
}
