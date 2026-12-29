use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_dsp::freeze::encode_stereo_f32_wav_bytes;
use unbound_daw_mcp::error::JSONRPC_INVALID_PARAMS;
use unbound_daw_mcp::ref_master_mix::{
    RefAcousticComparisonReport, RefAcousticProfile, RefMatchOutcome,
    TOOL_REF_COMPARE_ACOUSTIC_REPORT, TOOL_REF_EXTRACT_ACOUSTIC_PROFILE, TOOL_REF_MATCH_MASTER_MIX,
    ref_master_mix_tool_descriptors,
};
use unbound_daw_mcp::{ExecutionMode, McpSessionHost, build_daw_mcp_capability_registry};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn decode_outcome(value: &Value) -> RefMatchOutcome {
    let text = serde_json::to_string(value).unwrap();
    serde_json::from_str(&text).unwrap()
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
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!("job {job_id} did not complete in time");
}

#[test]
fn m8_schemas_and_capability_registry_enforce_contracts() {
    let descriptors = ref_master_mix_tool_descriptors();
    assert_eq!(descriptors.len(), 3);
    for desc in &descriptors {
        assert_eq!(
            desc.input_schema.get("additionalProperties"),
            Some(&Value::Bool(false)),
            "tool {} must set additionalProperties: false",
            desc.name
        );
    }

    let registry = build_daw_mcp_capability_registry();
    let extract_spec = registry.get("daw.ref_extract_acoustic_profile").unwrap();
    assert_eq!(extract_spec.risk, CommandRisk::ReadOnly);
    assert_eq!(extract_spec.execution_mode, CapabilityExecutionMode::Sync);

    let match_spec = registry.get("daw.ref_match_master_mix").unwrap();
    assert_eq!(match_spec.risk, CommandRisk::Mutating);
    assert_eq!(match_spec.execution_mode, CapabilityExecutionMode::AsyncJob);

    let compare_spec = registry.get("daw.ref_compare_acoustic_report").unwrap();
    assert_eq!(compare_spec.risk, CommandRisk::ReadOnly);
    assert_eq!(compare_spec.execution_mode, CapabilityExecutionMode::Sync);

    let mut host = demo_host();
    let err = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": { "kind": "wav_path", "path": "../escape.wav" }
            }),
        )
        .unwrap_err();
    assert_eq!(err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let unknown_err = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": { "kind": "wav_path", "path": "ok.wav" },
                "unexpected": true
            }),
        )
        .unwrap_err();
    assert_eq!(unknown_err.rpc_code(), JSONRPC_INVALID_PARAMS);
}

#[test]
fn m8_extract_profile_from_stereo_wav_inline_pcm_and_project_render() {
    let mut host = demo_host();
    let sr = 48_000_u32;
    let frames = 12_000_usize;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sr);
        let l = (0.35 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
            + 0.15 * (2.0 * std::f64::consts::PI * 1_760.0 * t).sin()) as f32;
        let r = (0.30 * (2.0 * std::f64::consts::PI * 220.0 * t + 0.6).sin()
            + 0.18 * (2.0 * std::f64::consts::PI * 3_520.0 * t).sin()) as f32;
        left.push(l);
        right.push(r);
    }

    let dir = unique_temp_dir("m8_ref_wav");
    let wav_path = dir.join("ref_stereo.wav");
    let wav_bytes =
        encode_stereo_f32_wav_bytes(SampleRate::new(sr).unwrap(), &left, &right).unwrap();
    fs::write(&wav_path, &wav_bytes).unwrap();

    let wav_res = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": { "kind": "wav_path", "path": wav_path.to_string_lossy() }
            }),
        )
        .unwrap();
    let wav_profile: RefAcousticProfile =
        serde_json::from_value(wav_res["profile"].clone()).unwrap();
    assert_eq!(wav_profile.sample_rate_hz, sr);
    assert!(wav_profile.integrated_lufs.is_finite());
    assert!(wav_profile.true_peak_dbtp.is_finite());
    assert!(wav_profile.spectral_tilt_db_per_oct.is_finite());
    assert!(wav_profile.stereo_width > 0.05);
    assert_eq!(wav_profile.nan_inf_count, 0);

    let pcm_res = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "inline_pcm",
                    "left": left,
                    "right": right,
                    "sample_rate_hz": sr
                }
            }),
        )
        .unwrap();
    let pcm_profile: RefAcousticProfile =
        serde_json::from_value(pcm_res["profile"].clone()).unwrap();
    assert_eq!(pcm_profile.source_hash, wav_profile.source_hash);

    let render_res = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "project_render",
                    "start_tick": 0,
                    "end_tick": 480,
                    "sample_rate_hz": 48000,
                    "seed": 7
                }
            }),
        )
        .unwrap();
    let render_profile: RefAcousticProfile =
        serde_json::from_value(render_res["profile"].clone()).unwrap();
    assert_eq!(render_profile.sample_rate_hz, 48_000);
    assert!(render_profile.duration_secs > 0.0);
    assert_eq!(render_profile.nan_inf_count, 0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn m8_async_ref_match_converges_and_commits_with_single_step_undo() {
    let mut host = demo_host();
    let base_res = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "project_render",
                    "start_tick": 0,
                    "end_tick": 240,
                    "sample_rate_hz": 48000,
                    "seed": 11
                }
            }),
        )
        .unwrap();
    let base_profile: RefAcousticProfile =
        serde_json::from_value(base_res["profile"].clone()).unwrap();

    let mut target_profile = base_profile.clone();
    target_profile.integrated_lufs = (base_profile.integrated_lufs + 3.0).min(-9.0);
    target_profile.spectral_bands.high_mid_dbfs += 2.5;
    target_profile.spectral_bands.presence_dbfs += 3.0;
    target_profile.spectral_bands.brilliance_dbfs += 3.0;
    target_profile.stereo_width = (base_profile.stereo_width + 0.12).min(0.85);

    let handle = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "target_profile": target_profile,
                "start_tick": 0,
                "end_tick": 240,
                "sample_rate_hz": 48000,
                "seed": 11,
                "max_iterations": 4,
                "max_eq_boost_db": 4.5,
                "true_peak_ceiling_dbtp": -1.0,
                "optimize_tracks": true,
                "apply_mode": "preview"
            }),
        )
        .unwrap();
    let job_id = handle["jobId"].as_str().unwrap().to_string();
    let final_status = poll_job_until_done(&mut host, &job_id);
    assert_eq!(
        final_status["state"].as_str(),
        Some("succeeded"),
        "job failed: {final_status}"
    );

    let outcome = decode_outcome(&final_status["result"]);
    assert!(outcome.error_after < outcome.error_before);
    assert!(outcome.improvement_ratio > 0.0);
    assert_eq!(outcome.after_profile.nan_inf_count, 0);
    assert!(outcome.after_profile.true_peak_dbtp <= -1.0);
    assert!(!outcome.proposed_commands.is_empty());

    let before_rev = host.bus().snapshot().revision;
    let before_master_fx = host.bus().snapshot().master_fx.clone();
    let _ = host
        .execute_commands(
            NonEmptyString::new("Apply M8 Reference Master Mix").unwrap(),
            outcome.proposed_commands.clone(),
            Some(before_rev),
            ExecutionMode::Commit,
        )
        .unwrap();
    assert_eq!(host.bus().snapshot().revision.get(), before_rev.get() + 1);
    assert!(host.bus().snapshot().master_fx.is_some());
    assert_ne!(host.bus().snapshot().master_fx, before_master_fx);

    let compare_res = host
        .call_tool(
            TOOL_REF_COMPARE_ACOUSTIC_REPORT,
            json!({
                "target_profile": target_profile,
                "start_tick": 0,
                "end_tick": 240,
                "sample_rate_hz": 48000,
                "seed": 11,
                "true_peak_ceiling_dbtp": -1.0
            }),
        )
        .unwrap();
    let comparison: RefAcousticComparisonReport =
        serde_json::from_value(compare_res["comparison"].clone()).unwrap();
    assert!(comparison.composite_error < outcome.error_before);
    assert!(comparison.true_peak_dbtp <= -1.0);

    let _ = host.call_tool("daw_history_undo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().master_fx, before_master_fx);
}

#[test]
fn m8_extreme_target_respects_ceiling_and_reports_residual_limitations() {
    let mut host = demo_host();
    let base_res = host
        .call_tool(
            TOOL_REF_EXTRACT_ACOUSTIC_PROFILE,
            json!({
                "source": {
                    "kind": "project_render",
                    "start_tick": 0,
                    "end_tick": 240,
                    "sample_rate_hz": 48000,
                    "seed": 3
                }
            }),
        )
        .unwrap();
    let mut extreme_target: RefAcousticProfile =
        serde_json::from_value(base_res["profile"].clone()).unwrap();
    extreme_target.integrated_lufs = -1.5;
    extreme_target.spectral_bands.sub_bass_dbfs += 24.0;
    extreme_target.stereo_width = 0.99;

    let handle = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "target_profile": extreme_target,
                "start_tick": 0,
                "end_tick": 240,
                "sample_rate_hz": 48000,
                "seed": 3,
                "max_iterations": 4,
                "max_eq_boost_db": 3.0,
                "true_peak_ceiling_dbtp": -1.0
            }),
        )
        .unwrap();
    let job_id = handle["jobId"].as_str().unwrap().to_string();
    let final_status = poll_job_until_done(&mut host, &job_id);
    assert_eq!(
        final_status["state"].as_str(),
        Some("succeeded"),
        "job failed: {final_status}"
    );

    let outcome = decode_outcome(&final_status["result"]);
    assert_eq!(outcome.after_profile.nan_inf_count, 0);
    assert!(outcome.after_profile.true_peak_dbtp <= -1.0);
    assert!(!outcome.residual_limitations.is_empty());

    let cancel_handle = host
        .call_tool(
            TOOL_REF_MATCH_MASTER_MIX,
            json!({
                "target_profile": extreme_target,
                "start_tick": 0,
                "end_tick": 960,
                "sample_rate_hz": 48000,
                "seed": 5,
                "max_iterations": 12
            }),
        )
        .unwrap();
    let cancel_job_id = cancel_handle["jobId"].as_str().unwrap().to_string();
    let _ = host
        .call_tool("job.cancel", json!({ "jobId": cancel_job_id }))
        .unwrap();
    let listed = host.call_tool("job.list", json!({})).unwrap();
    assert!(listed["jobs"].as_array().is_some_and(|arr| arr.len() >= 2));
}
