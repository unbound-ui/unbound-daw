use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve, WaveformPeaks};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_daw_dsp::audio_clip::DecodedAudioAsset;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_mcp::error::{
    ERR_BASE_REVISION_CONFLICT, ERR_TRACK_FROZEN_WRITE_PROTECTED, JSONRPC_INVALID_PARAMS,
    JSONRPC_METHOD_NOT_FOUND,
};
use unbound_daw_mcp::patch_synth_v2::{
    TOOL_PATCH_V2_LIST_ENGINES, TOOL_PATCH_V2_MATCH_AUDIO, TOOL_PATCH_V2_VERIFY_PLAYABILITY,
};
use unbound_daw_mcp::ref_master_mix::{
    TOOL_REF_COMPARE_ACOUSTIC_REPORT, TOOL_REF_EXTRACT_ACOUSTIC_PROFILE, TOOL_REF_MATCH_MASTER_MIX,
};
use unbound_daw_mcp::{
    McpSessionHost, build_daw_mcp_capability_registry, capability_execution_mode_for,
    capability_risk_for,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn poll_job_until_done(host: &mut McpSessionHost, job_id: &str) -> Value {
    for _ in 0..2000 {
        let status = host
            .call_tool("job.status", json!({ "jobId": job_id }))
            .unwrap();
        let state = status["state"].as_str().unwrap_or_default();
        if matches!(state, "succeeded" | "failed" | "cancelled") {
            return status;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("job {job_id} did not reach terminal state");
}

#[test]
fn m8_capability_registry_ssot_and_dispatch_alignment() {
    let registry = build_daw_mcp_capability_registry();
    let specs = registry.list();
    assert!(!specs.is_empty());

    let mut host = demo_host();
    let mut seen_names = BTreeSet::new();

    for spec in &specs {
        assert!(
            seen_names.insert(spec.name.clone()),
            "duplicate capability spec {}",
            spec.name
        );
        assert_eq!(spec.risk, capability_risk_for(&spec.name));
        assert_eq!(
            spec.execution_mode,
            capability_execution_mode_for(&spec.name)
        );
        let mcp_name = spec.mcp_tool_name();
        let probe = host.call_tool(&mcp_name, json!({ "__m8_ssot_probe__": true }));
        if let Err(err) = probe {
            assert_ne!(
                err.rpc_code(),
                JSONRPC_METHOD_NOT_FOUND,
                "registered tool {mcp_name} ({}) is missing from dispatch_tool",
                spec.name
            );
        }
    }

    let expected_m8 = [
        (
            "daw.theory_generate_sections",
            CommandRisk::Mutating,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.theory_generate_harmony",
            CommandRisk::Mutating,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.theory_generate_counterpoint",
            CommandRisk::Mutating,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.theory_generate_drum_groove",
            CommandRisk::Mutating,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.timbre_describe_semantic",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.timbre_list_style_macros",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.timbre_apply_style_macro",
            CommandRisk::Mutating,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.patch_v2_list_engines",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.patch_v2_match_audio",
            CommandRisk::Mutating,
            CapabilityExecutionMode::AsyncJob,
        ),
        (
            "daw.patch_v2_verify_playability",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.ref_extract_acoustic_profile",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
        (
            "daw.ref_match_master_mix",
            CommandRisk::Mutating,
            CapabilityExecutionMode::AsyncJob,
        ),
        (
            "daw.ref_compare_acoustic_report",
            CommandRisk::ReadOnly,
            CapabilityExecutionMode::Sync,
        ),
    ];

    for (canonical, risk, mode) in expected_m8 {
        let spec = registry
            .get(canonical)
            .unwrap_or_else(|| panic!("missing M8 capability {canonical}"));
        assert_eq!(spec.risk, risk, "risk mismatch for {canonical}");
        assert_eq!(spec.execution_mode, mode, "mode mismatch for {canonical}");
        assert_eq!(
            spec.input_schema.get("additionalProperties"),
            Some(&Value::Bool(false)),
            "M8 tool {canonical} must set additionalProperties: false"
        );
    }
}

#[test]
fn m8_all_tools_reject_unknown_fields_including_nested_profiles() {
    let mut host = demo_host();
    let m8_tools = [
        "daw_theory_generate_sections",
        "daw_theory_generate_harmony",
        "daw_theory_generate_counterpoint",
        "daw_theory_generate_drum_groove",
        "daw_timbre_describe_semantic",
        "daw_timbre_list_style_macros",
        "daw_timbre_apply_style_macro",
        TOOL_PATCH_V2_LIST_ENGINES,
        TOOL_PATCH_V2_MATCH_AUDIO,
        TOOL_PATCH_V2_VERIFY_PLAYABILITY,
        TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
        TOOL_REF_MATCH_MASTER_MIX,
        TOOL_REF_COMPARE_ACOUSTIC_REPORT,
    ];

    for tool in m8_tools {
        let err = host
            .call_tool(tool, json!({ "__unexpected_field__": 123 }))
            .unwrap_err();
        assert_eq!(
            err.rpc_code(),
            JSONRPC_INVALID_PARAMS,
            "tool {tool} must reject unknown fields"
        );
    }

    let registry = build_daw_mcp_capability_registry();
    for canonical in [
        "daw.ref_match_master_mix",
        "daw.ref_compare_acoustic_report",
    ] {
        let spec = registry.get(canonical).unwrap();
        let target_schema = &spec.input_schema["properties"]["target_profile"];
        assert_eq!(
            target_schema.get("additionalProperties"),
            Some(&Value::Bool(false)),
            "{canonical}.target_profile must declare additionalProperties: false"
        );
        assert!(
            target_schema["properties"].is_object(),
            "{canonical}.target_profile must declare concrete properties"
        );
    }

    let extracted = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": vec![0.25_f32; 4800],
                    "right": vec![0.25_f32; 4800],
                    "sample_rate_hz": 48000
                }
            }),
        )
        .unwrap();
    let mut bad_profile = extracted["profile"].clone();
    bad_profile
        .as_object_mut()
        .unwrap()
        .insert("rogue_field".to_string(), json!(true));
    let nested_err = host
        .call_tool(
            TOOL_REF_COMPARE_ACOUSTIC_REPORT,
            json!({
                "target_profile": bad_profile,
                "start_tick": 0,
                "end_tick": 960
            }),
        )
        .unwrap_err();
    assert_eq!(nested_err.rpc_code(), JSONRPC_INVALID_PARAMS);
}

#[test]
fn m8_async_jobs_support_cancel_frozen_guard_cas_commit_and_single_undo() {
    let mut host = demo_host();
    let first_track_id = *host.bus().snapshot().tracks.keys().next().unwrap();
    let initial_rev = host.bus().revision();

    host.call_tool(
        "daw_freeze_track",
        json!({ "track_id": first_track_id.get() }),
    )
    .unwrap();
    let frozen_rev = host.bus().revision();

    let patch_frozen_err = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": vec![0.2_f32; 4096],
                "sample_rate_hz": 48000,
                "apply_to_track_id": first_track_id.get()
            }),
        )
        .unwrap_err();
    assert_eq!(
        patch_frozen_err.rpc_code(),
        ERR_TRACK_FROZEN_WRITE_PROTECTED
    );

    let ref_frozen_err = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "reference_source": {
                    "kind": "inline_pcm",
                    "left": vec![0.2_f32; 4800],
                    "right": vec![0.2_f32; 4800],
                    "sample_rate_hz": 48000
                },
                "start_tick": 0,
                "end_tick": 960,
                "optimize_tracks": true
            }),
        )
        .unwrap_err();
    assert_eq!(ref_frozen_err.rpc_code(), ERR_TRACK_FROZEN_WRITE_PROTECTED);

    host.call_tool(
        "daw_unfreeze_track",
        json!({ "track_id": first_track_id.get() }),
    )
    .unwrap();
    let rev_before_cancel = host.bus().revision();
    assert!(rev_before_cancel.get() > frozen_rev.get());
    assert!(rev_before_cancel.get() > initial_rev.get());

    let stale_err = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": vec![0.2_f32; 4096],
                "sample_rate_hz": 48000,
                "apply_to_track_id": first_track_id.get(),
                "expected_revision": initial_rev.get()
            }),
        )
        .unwrap_err();
    assert_eq!(stale_err.rpc_code(), ERR_BASE_REVISION_CONFLICT);

    let cancel_job = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "reference_source": {
                    "kind": "inline_pcm",
                    "left": vec![0.3_f32; 9600],
                    "right": vec![0.3_f32; 9600],
                    "sample_rate_hz": 48000
                },
                "start_tick": 0,
                "end_tick": 1920,
                "max_iterations": 12,
                "optimize_tracks": true
            }),
        )
        .unwrap();
    let cancel_job_id = cancel_job["jobId"].as_str().unwrap().to_string();
    let _ = host
        .call_tool("job.cancel", json!({ "jobId": cancel_job_id }))
        .unwrap();
    let cancel_done = poll_job_until_done(&mut host, &cancel_job_id);
    assert_eq!(cancel_done["state"], "cancelled");
    assert_eq!(host.bus().revision(), rev_before_cancel);

    let ref_job = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "reference_source": {
                    "kind": "inline_pcm",
                    "left": vec![0.25_f32; 4800],
                    "right": vec![0.25_f32; 4800],
                    "sample_rate_hz": 48000
                },
                "start_tick": 0,
                "end_tick": 960,
                "max_iterations": 2,
                "apply_mode": "commit",
                "expected_revision": rev_before_cancel.get()
            }),
        )
        .unwrap();
    let ref_job_id = ref_job["jobId"].as_str().unwrap().to_string();
    let ref_done = poll_job_until_done(&mut host, &ref_job_id);
    assert_eq!(ref_done["state"], "succeeded");
    assert_eq!(ref_done["result"]["applied_to_bus"], false);
    assert_eq!(host.bus().revision(), rev_before_cancel);
    let proposal_id = ref_done["result"]["proposal_id"].as_u64().unwrap();

    let preview_res = host
        .call_tool(
            "daw_mastering_preview_ab",
            json!({
                "proposal_id": proposal_id,
                "start_tick": 0,
                "end_tick": 960
            }),
        )
        .unwrap();
    assert_eq!(preview_res["proposal_id"], proposal_id);

    let project_before_commit = (*host.bus().snapshot()).clone();
    let commit_res = host
        .call_tool(
            "daw_proposal_commit",
            json!({
                "proposal_id": proposal_id,
                "expected_revision": rev_before_cancel.get(),
                "allow_gate_warning": true
            }),
        )
        .unwrap();
    assert_eq!(commit_res["status"], "committed");
    assert!(host.bus().revision().get() > rev_before_cancel.get());

    host.call_tool("daw_history_undo", json!({})).unwrap();
    let mut after_undo = (*host.bus().snapshot()).clone();
    after_undo.revision = project_before_commit.revision;
    assert_eq!(after_undo, project_before_commit);
}

#[test]
fn m8_ref_master_mix_uses_host_audio_asset_store() {
    let mut project = (*build_demo_project().unwrap()).clone();
    for track in project.tracks.values_mut() {
        track.clips.clear();
        track.audio_clips.clear();
    }
    let track_id = *project.tracks.keys().next().unwrap();
    let asset_id = project.id_allocator.allocate_audio_asset().unwrap();
    let clip_id = project.id_allocator.allocate_audio_clip().unwrap();

    let sample_rate_hz = 48_000_u32;
    let frame_count = 48_000_usize;
    let mut left = Vec::with_capacity(frame_count);
    let mut right = Vec::with_capacity(frame_count);
    for idx in 0..frame_count {
        let t = idx as f32 / 48_000.0;
        let sample = (std::f32::consts::TAU * 440.0 * t).sin() * 0.35;
        left.push(sample);
        right.push(sample);
    }

    let asset_ref = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new("Sine440").unwrap(),
        relative_path: "sine440.wav".to_string(),
        sample_rate_hz,
        channels: 2,
        frame_count: frame_count as u64,
        content_fnv1a_64: 0x1234_5678_9abc_def0,
        extra_fields: BTreeMap::new(),
    };
    project.audio_assets.insert(asset_id, asset_ref);

    let audio_clip = AudioClip {
        id: clip_id,
        asset_id,
        name: NonEmptyString::new("AudioClip").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };
    project
        .tracks
        .get_mut(&track_id)
        .unwrap()
        .audio_clips
        .insert(clip_id, audio_clip);

    let mut host = McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap();
    host.audio_assets_mut().insert(Arc::new(DecodedAudioAsset {
        asset_id,
        sample_rate_hz,
        original_channels: 2,
        left: left.into(),
        right: right.into(),
        content_fnv1a_64: 0x1234_5678_9abc_def0,
        peaks: WaveformPeaks::default(),
    }));

    let extracted = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "project_render",
                    "start_tick": 0,
                    "end_tick": 960,
                    "sample_rate_hz": 48000
                }
            }),
        )
        .unwrap();
    let peak_dbfs = extracted["profile"]["peak_dbfs"].as_f64().unwrap();
    assert!(
        peak_dbfs > -20.0,
        "expected non-silent project render using host AudioAssetStore, got peak {peak_dbfs} dBFS"
    );
}
