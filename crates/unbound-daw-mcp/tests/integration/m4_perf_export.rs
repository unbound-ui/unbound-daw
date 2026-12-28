use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use unbound_daw_core::autosave::{AutosavePolicy, write_autosave_slot};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::persistence::save_atomic;
use unbound_daw_dsp::demo::build_demo_project;
use unbound_daw_dsp::offline::read_wav_stereo;
use unbound_daw_dsp::telemetry::node_kind_cpu_weight;
use unbound_daw_mcp::error::{ERR_ENTITY_OR_ID, JSONRPC_INVALID_PARAMS};
use unbound_daw_mcp::perf_export::{
    BatchStemDeliveryReport, PerfStressGateReport, ProjectPerfProfileReport, RecoveryAuditReport,
    RecoveryAuditStatus, TOOL_EXPORT_STEMS_DELIVERY, TOOL_PERF_PROFILE_PROJECT,
    TOOL_PERF_STRESS_GATE, TOOL_RECOVERY_AUDIT, dispatch_perf_export_tool,
    perf_export_tool_descriptors, register_tools,
};
use unbound_daw_mcp::service::McpSessionHost;

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn track_weight(host: &McpSessionHost, track_id: TrackId) -> f64 {
    let snap = host.bus().snapshot();
    let track = snap.tracks.get(&track_id).unwrap();
    track
        .patch
        .nodes
        .values()
        .filter(|node| !node.bypass)
        .map(|node| node_kind_cpu_weight(node.kind.as_str()))
        .sum()
}

#[test]
fn schemas_enforce_additional_properties_false() {
    let descriptors = perf_export_tool_descriptors();
    assert_eq!(descriptors.len(), 5);
    assert_eq!(register_tools().len(), 5);

    for desc in &descriptors {
        assert_eq!(
            desc.input_schema.get("additionalProperties"),
            Some(&Value::Bool(false)),
            "tool {} must set additionalProperties: false",
            desc.name
        );
    }

    let mut host = demo_host();
    assert!(dispatch_perf_export_tool(&mut host, "daw_unknown_perf_tool", json!({})).is_none());

    let extra_cases = [
        (TOOL_PERF_PROFILE_PROJECT, json!({ "unexpected": true })),
        (TOOL_PERF_STRESS_GATE, json!({ "unexpected": 1 })),
        (
            TOOL_EXPORT_STEMS_DELIVERY,
            json!({ "output_dir": "out", "unexpected": "x" }),
        ),
        (
            TOOL_RECOVERY_AUDIT,
            json!({ "project_path": "a.json", "unexpected": 42 }),
        ),
    ];

    for (name, args) in extra_cases {
        let err = dispatch_perf_export_tool(&mut host, name, args)
            .unwrap()
            .unwrap_err();
        assert_eq!(err.rpc_code(), JSONRPC_INVALID_PARAMS, "tool {name}");
    }
}

#[test]
fn perf_profile_ranks_hotspots_and_recommends_freeze() {
    let mut host = demo_host();
    let snap = host.bus().snapshot();
    let mut track_ids: Vec<TrackId> = snap.tracks.keys().copied().collect();
    assert!(track_ids.len() >= 2);
    let rev = snap.revision.get();

    let frozen_id = track_ids.pop().unwrap();
    let _ = host
        .call_tool(
            "daw_freeze_track",
            json!({
                "track_id": frozen_id.get(),
                "expected_revision": rev
            }),
        )
        .unwrap();

    let expected_top = *track_ids
        .iter()
        .max_by(|a, b| track_weight(&host, **a).total_cmp(&track_weight(&host, **b)))
        .unwrap();

    let val = dispatch_perf_export_tool(
        &mut host,
        TOOL_PERF_PROFILE_PROJECT,
        json!({
            "sample_rate_hz": 48000,
            "buffer_frames": 256,
            "duration_secs": 0.1,
            "seed": 7
        }),
    )
    .unwrap()
    .unwrap();

    let report: ProjectPerfProfileReport = serde_json::from_value(val).unwrap();
    assert_eq!(report.track_count, snap.tracks.len());
    assert_eq!(report.frozen_track_count, 1);
    assert!(report.blocks_rendered > 0);
    assert!(report.budget_us > 0.0);
    assert!(report.p50_us <= report.p95_us);
    assert!(report.p95_us <= report.p99_us);
    assert_eq!(report.track_hotspots.len(), snap.tracks.len());
    assert_eq!(report.track_hotspots[0].track_id, expected_top);

    for window in report.track_hotspots.windows(2) {
        assert!(window[0].cpu_weight >= window[1].cpu_weight);
    }

    let frozen_entry = report
        .track_hotspots
        .iter()
        .find(|e| e.track_id == frozen_id)
        .unwrap();
    assert!(frozen_entry.is_frozen);
    assert!(!frozen_entry.freeze_recommended);
    assert_eq!(frozen_entry.cpu_weight, 0.0);
    assert!(!report.recommendations.is_empty());
}

#[test]
fn stress_gate_scales_tracks_and_reports_budget() {
    let mut host = demo_host();
    let base_tracks = host.bus().snapshot().tracks.len();

    let val = dispatch_perf_export_tool(
        &mut host,
        TOOL_PERF_STRESS_GATE,
        json!({
            "sample_rate_hz": 48000,
            "buffer_frames": 256,
            "duration_secs": 0.05,
            "track_multiplier": 2,
            "seed": 11
        }),
    )
    .unwrap()
    .unwrap();

    let report: PerfStressGateReport = serde_json::from_value(val).unwrap();
    assert_eq!(report.track_multiplier, 2);
    assert_eq!(report.effective_track_count, base_tracks * 2);
    assert!(report.blocks_rendered > 0);
    assert_eq!(report.nan_inf_count, 0);
    assert!(report.suggested_buffer_frames >= 64);
    assert_eq!(report.passed, report.realtime_ok && report.acoustic_ok);

    let err = dispatch_perf_export_tool(
        &mut host,
        TOOL_PERF_STRESS_GATE,
        json!({ "track_multiplier": 99 }),
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let err = dispatch_perf_export_tool(
        &mut host,
        TOOL_PERF_STRESS_GATE,
        json!({ "buffer_frames": 333 }),
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(err.rpc_code(), JSONRPC_INVALID_PARAMS);
}

#[test]
fn batch_stem_export_writes_wav_and_audits_loudness() {
    let mut host = demo_host();
    let track_ids: Vec<TrackId> = host.bus().snapshot().tracks.keys().copied().collect();
    assert!(track_ids.len() >= 2);
    let out_dir = unique_temp_dir("m4_stems_export");

    let handle = dispatch_perf_export_tool(
        &mut host,
        TOOL_EXPORT_STEMS_DELIVERY,
        json!({
            "output_dir": out_dir.to_string_lossy(),
            "export_mode": "selected_tracks",
            "track_ids": [track_ids[0].get(), track_ids[1].get()],
            "include_master": true,
            "sample_rate_hz": 48000,
            "duration_secs": 0.1,
            "target_lufs": -14.0,
            "max_true_peak_dbtp": -1.0,
            "seed": 5
        }),
    )
    .unwrap()
    .unwrap();

    let job_id = handle["jobId"]
        .as_str()
        .expect("async export jobId")
        .to_string();
    let mut final_status = Value::Null;
    for _ in 0..200 {
        let status = host
            .call_tool("job_status", json!({ "jobId": job_id }))
            .unwrap();
        let state = status["state"].as_str().unwrap_or_default();
        if matches!(state, "succeeded" | "failed" | "cancelled") {
            final_status = status;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    assert_eq!(final_status["state"].as_str(), Some("succeeded"));
    let report: BatchStemDeliveryReport =
        serde_json::from_value(final_status["result"].clone()).unwrap();
    assert_eq!(report.files_written, 3);
    assert!(report.total_bytes > 0);
    for stem in &report.stems {
        let p = PathBuf::from(&stem.file_path);
        assert!(p.exists());
        let (sr, left, right) = read_wav_stereo(&p).unwrap();
        assert_eq!(sr.get(), 48_000);
        assert_eq!(left.len(), 4_800);
        assert_eq!(right.len(), 4_800);
        assert_eq!(stem.sha256.len(), 64);
        assert_eq!(stem.nan_inf_count, 0);
    }

    let missing_err = dispatch_perf_export_tool(
        &mut host,
        TOOL_EXPORT_STEMS_DELIVERY,
        json!({
            "output_dir": out_dir.to_string_lossy(),
            "export_mode": "selected_tracks",
            "track_ids": [99999]
        }),
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(missing_err.rpc_code(), ERR_ENTITY_OR_ID);

    let traversal_err = dispatch_perf_export_tool(
        &mut host,
        TOOL_EXPORT_STEMS_DELIVERY,
        json!({
            "output_dir": "../escape",
            "export_mode": "master_only"
        }),
    )
    .unwrap()
    .unwrap_err();
    assert_eq!(traversal_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn recovery_audit_validates_project_and_autosave_read_only() {
    let mut host = demo_host();
    let dir = unique_temp_dir("m4_recovery_audit");
    let project_path = dir.join("song.udaw.json");
    let autosave_dir = dir.join("autosave");
    fs::create_dir_all(&autosave_dir).unwrap();

    let snapshot = host.working_snapshot(unbound_daw_mcp::ExecutionMode::Commit);
    save_atomic(&project_path, &snapshot).unwrap();

    let healthy_val = dispatch_perf_export_tool(
        &mut host,
        TOOL_RECOVERY_AUDIT,
        json!({
            "project_path": project_path.to_string_lossy()
        }),
    )
    .unwrap()
    .unwrap();
    let healthy: RecoveryAuditReport = serde_json::from_value(healthy_val).unwrap();
    assert_eq!(healthy.status, RecoveryAuditStatus::Healthy);
    assert!(healthy.read_only);
    assert!(healthy.project_file.unwrap().readable);

    let policy = AutosavePolicy::default();
    write_autosave_slot(
        &autosave_dir,
        "demo-project",
        Some(&project_path),
        &snapshot,
        &policy,
        1_700_000_000_000,
    )
    .unwrap();

    fs::write(&project_path, "{corrupt json").unwrap();
    let rec_val = dispatch_perf_export_tool(
        &mut host,
        TOOL_RECOVERY_AUDIT,
        json!({
            "project_path": project_path.to_string_lossy(),
            "autosave_dir": autosave_dir.to_string_lossy()
        }),
    )
    .unwrap()
    .unwrap();
    let rec: RecoveryAuditReport = serde_json::from_value(rec_val).unwrap();
    assert_eq!(rec.status, RecoveryAuditStatus::RecoveryAvailable);
    assert!(!rec.project_file.unwrap().readable);
    let asv = rec.autosave.unwrap();
    assert!(asv.recovery_ready);
    assert_eq!(asv.valid_slots, 1);
    assert_eq!(asv.corrupt_slots, 0);
    assert!(project_path.exists());

    let empty_err = dispatch_perf_export_tool(&mut host, TOOL_RECOVERY_AUDIT, json!({}))
        .unwrap()
        .unwrap_err();
    assert_eq!(empty_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let _ = fs::remove_dir_all(&dir);
}
