use serde_json::json;
use unbound_daw_core::acoustic::{
    AcousticReport, BandEnergies, DetailedAcousticReport, SpectralBandProfile,
};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_dsp::{NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_SVF_FILTER, build_demo_project};
use unbound_daw_mcp::{
    AcousticGatePolicy, AcousticGateProfile, ERR_TELEMETRY_RENDER_INVALID, GateVerdictStatus,
    JSONRPC_INVALID_PARAMS, McpSessionHost, RESOURCE_TELEMETRY_LAST_REPORT, evaluate_acoustic_gate,
};

fn demo_host() -> McpSessionHost {
    let project = (*build_demo_project().unwrap()).clone();
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

fn empty_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Silent Project").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap()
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

#[test]
fn demo_project_passes_telemetry_and_updates_last_report_resource() {
    let mut host = demo_host();

    let res = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 42,
                "start_tick": 0,
                "end_tick": 3840,
                "policy": {
                    "profile": "clean_mix",
                    "max_true_peak_dbtp": 0.0
                }
            }),
        )
        .unwrap();

    assert_ne!(res["verdict"]["status"], "fail");
    assert!(res["report"]["core"]["frame_count"].as_u64().unwrap() > 0);
    assert_eq!(res["report"]["core"]["nan_inf_count"], 0);
    assert_eq!(res["report"]["sample_rate_hz"], 48000);
    assert!(res["report"]["spectral_bands"]["low_mid_dbfs"].is_number());
    assert!(res["report"]["acoustic_features"]["spectral_centroid_hz"].is_number());
    assert!(
        res["report"]["acoustic_features"]["envelope_profile"]["envelope_rms_curve"]
            .as_array()
            .unwrap()
            .len()
            == 16
    );

    let last = host.read_resource(RESOURCE_TELEMETRY_LAST_REPORT).unwrap();
    assert_eq!(last["available"], true);
    assert_eq!(last["last_report"]["seed"], 42);
}

#[test]
fn silent_project_and_excessive_duration_are_rejected() {
    let mut host = empty_host();

    let res = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 7,
                "start_tick": 0,
                "end_tick": 1920
            }),
        )
        .unwrap();

    assert_eq!(res["verdict"]["status"], "fail");
    let findings = res["verdict"]["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["code"] == "silence_detected" && f["severity"] == "fail")
    );

    let dur_err = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 7,
                "start_tick": 0,
                "end_tick": 960000
            }),
        )
        .unwrap_err();
    assert_eq!(dur_err.rpc_code(), ERR_TELEMETRY_RENDER_INVALID);
}

#[test]
fn clean_mix_fails_hard_clipping_while_saturated_profile_downgrades_to_warning() {
    let controlled_saturated = DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.96,
            peak_dbfs: -0.35,
            rms_abs: 0.35,
            rms_dbfs: -9.1,
            dc_offset_l: 0.0005,
            dc_offset_r: -0.0004,
            clip_sample_count: 120,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -11.0,
                mid_dbfs: -10.5,
                high_dbfs: -14.0,
            },
            approx_lufs: -5.2,
            max_step_delta: 0.4,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -5.2,
        lufs_gated: false,
        true_peak_abs: 0.96,
        true_peak_dbtp: -0.35,
        clip_ratio: 120.0 / 96_000.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -15.0,
            bass_dbfs: -11.0,
            low_mid_dbfs: -10.8,
            high_mid_dbfs: -10.5,
            presence_dbfs: -12.0,
            brilliance_dbfs: -14.0,
        },
        acoustic_features: None,
    };

    let clean_verdict =
        evaluate_acoustic_gate(&controlled_saturated, &AcousticGatePolicy::clean_mix());
    assert_eq!(clean_verdict.status, GateVerdictStatus::Fail);
    assert!(
        clean_verdict
            .findings
            .iter()
            .any(|f| f.code == "hard_clipping")
    );

    let sat_verdict = evaluate_acoustic_gate(
        &controlled_saturated,
        &AcousticGatePolicy::saturated_sound_design(),
    );
    assert_eq!(sat_verdict.status, GateVerdictStatus::Warning);
    assert!(
        sat_verdict
            .findings
            .iter()
            .any(|f| f.code == "controlled_saturation_clipping")
    );

    let mut host = demo_host();
    let limiter_nodes: Vec<(u64, u64)> = host
        .bus()
        .snapshot()
        .tracks
        .values()
        .flat_map(|track| {
            track.patch.nodes.values().filter_map(move |node| {
                if node.kind.as_str() == NODE_KIND_FX_SOFT_LIMITER {
                    Some((track.id.get(), node.id.get()))
                } else {
                    None
                }
            })
        })
        .collect();
    for (tid, nid) in limiter_nodes {
        host.call_tool(
            "daw_set_patch_bypass",
            json!({
                "track_id": tid,
                "node_id": nid,
                "bypass": true
            }),
        )
        .unwrap();
    }

    let track_ids: Vec<u64> = host
        .bus()
        .snapshot()
        .tracks
        .keys()
        .map(|id| id.get())
        .collect();
    for tid in track_ids {
        host.call_tool(
            "daw_set_track_mix",
            json!({
                "track_id": tid,
                "gain_db": 12.0
            }),
        )
        .unwrap();
    }

    let hot_clean = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 11,
                "start_tick": 0,
                "end_tick": 3840,
                "policy": { "profile": "clean_mix" }
            }),
        )
        .unwrap();
    assert_eq!(hot_clean["verdict"]["status"], "fail");
    assert!(
        hot_clean["report"]["core"]["clip_sample_count"]
            .as_u64()
            .unwrap()
            > 0
            || hot_clean["report"]["true_peak_dbtp"].as_f64().unwrap() > -1.0
    );
}

#[test]
fn custom_policy_band_assertions_and_ab_lowpass_cutoff_attenuate_high_band() {
    let mut host = demo_host();
    let (track_id, filter_node_id) = find_filter_node(&host);

    host.call_tool(
        "daw_set_track_mix",
        json!({
            "track_id": track_id.get(),
            "solo": true
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_set_patch_param",
        json!({
            "track_id": track_id.get(),
            "node_id": filter_node_id.get(),
            "key": "cutoff_hz",
            "value": { "type": "float", "value": 12000.0 }
        }),
    )
    .unwrap();

    host.call_tool(
        "daw_preview_begin",
        json!({
            "label": "Lower filter cutoff",
            "commands": [{
                "type": "set_patch_node_param",
                "track_id": track_id.get(),
                "node_id": filter_node_id.get(),
                "key": "cutoff_hz",
                "value": { "type": "float", "value": 300.0 }
            }]
        }),
    )
    .unwrap();

    let cmp = host
        .call_tool(
            "daw_compare_preview_acoustics",
            json!({
                "sample_rate_hz": 48000,
                "seed": 99,
                "start_tick": 0,
                "end_tick": 3840,
                "policy": {
                    "profile": "custom",
                    "min_rms_dbfs": -60.0,
                    "max_true_peak_dbtp": 0.5,
                    "band_assertions": {
                        "low": { "min_dbfs": -60.0 }
                    }
                }
            }),
        )
        .unwrap();

    assert_eq!(
        cmp["candidate_verdict"]["profile"],
        serde_json::to_value(AcousticGateProfile::Custom).unwrap()
    );
    let high_delta = cmp["delta"]["delta_band_energies"]["high_dbfs"]
        .as_f64()
        .unwrap();
    assert!(
        high_delta < -1.0,
        "expected high-band attenuation after lowering lowpass cutoff_hz, got delta {high_delta}"
    );
}

#[test]
fn unified_gate_policy_rejects_unknown_fields_and_invalid_bounds() {
    let mut host = demo_host();

    let unknown_err = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 1,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": {
                    "profile": "clean_mix",
                    "unknown_gate_field": 123
                }
            }),
        )
        .unwrap_err();
    assert_eq!(unknown_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let invalid_policy_err = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 1,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": {
                    "profile": "custom",
                    "max_clip_ratio": 1.5
                }
            }),
        )
        .unwrap_err();
    assert_eq!(invalid_policy_err.rpc_code(), JSONRPC_INVALID_PARAMS);

    let step_delta_res = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 1,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": {
                    "profile": "custom",
                    "max_step_delta": 0.0001
                }
            }),
        )
        .unwrap();
    assert_eq!(step_delta_res["verdict"]["status"], "fail");
}
