use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use unbound_app::control_plane::CancellationToken;
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::IdAllocator;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamValue};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::offline::OfflineRenderer;
use unbound_daw_dsp::registry::DspNodeRegistry;
use unbound_daw_mcp::patch_synth_v2::{
    DomainFit, EngineCatalog, EngineFamily, MatchAudioOptions, MatchAudioResult, PlayabilityReport,
    TOOL_PATCH_V2_LIST_ENGINES, TOOL_PATCH_V2_MATCH_AUDIO, TOOL_PATCH_V2_VERIFY_PLAYABILITY,
    apply_matched_patch_to_track, build_single_instrument_patch, classify_engine_family,
    run_multi_engine_patch_match,
};
use unbound_daw_mcp::{
    ExecutionMode, McpSessionHost, build_daw_mcp_capability_registry,
    capability_execution_mode_for, capability_risk_for,
};

fn build_empty_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("M8 Patch V2 Test").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap()
}

fn render_synth_target(
    engine_kind: &str,
    params: &BTreeMap<String, ParamValue>,
    midi_pitch: u8,
    duration_secs: f64,
    sample_rate_hz: u32,
) -> Vec<f32> {
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let sample_rate = SampleRate::new(sample_rate_hz).unwrap();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("TargetGen").unwrap(), timebase);
    let track_id = project.id_allocator.allocate_track().unwrap();
    let clip_id = project.id_allocator.allocate_clip().unwrap();
    let note_id = project.id_allocator.allocate_note().unwrap();
    let patch =
        build_single_instrument_patch(engine_kind, params, &mut project.id_allocator).unwrap();

    let total_ticks = ((duration_secs * 2.0 * PPQ as f64).round() as u64).max(PPQ);
    let note_ticks = ((total_ticks as f64 * 0.72).round() as u64).max(PPQ / 2);

    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::ZERO,
            duration: TickDuration::new(note_ticks).unwrap(),
            pitch: MidiPitch::new(midi_pitch).unwrap(),
            velocity: MidiVelocity::new(100).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );

    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("Target").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(total_ticks).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("TargetTrack").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch,
            clips,
            audio_clips: BTreeMap::new(),
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let frames = (duration_secs * f64::from(sample_rate_hz)).round() as u64;
    let rendered = OfflineRenderer::render_buffer_with_assets(
        &Arc::new(project),
        sample_rate,
        RenderSeed::new(42),
        SampleFrame::new(0),
        SampleFrame::new(frames),
        &registry,
        &assets,
    )
    .unwrap();
    rendered
        .left
        .iter()
        .zip(rendered.right.iter())
        .map(|(&l, &r)| 0.5 * (l + r))
        .collect()
}

fn poll_job_to_completion(host: &mut McpSessionHost, job_id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let status = host
            .call_tool("job_status", json!({ "jobId": job_id }))
            .unwrap();
        let state = status
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if state == "succeeded" || state == "failed" || state == "cancelled" {
            return status;
        }
        assert!(
            Instant::now() < deadline,
            "job {job_id} timed out in state {state}"
        );
        thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn m8_list_engines_discovers_registry_families_and_priors() {
    let mut host = build_empty_host();
    let payload = host
        .call_tool(TOOL_PATCH_V2_LIST_ENGINES, json!({}))
        .unwrap();
    let catalog: EngineCatalog = serde_json::from_value(payload).unwrap();
    assert!(catalog.total_engines >= 6);
    assert!(catalog.engines.iter().any(|e| e.kind == "synth.pluck"));
    assert!(catalog.engines.iter().any(|e| e.kind == "synth.pad"));
    assert!(catalog.engines.iter().any(|e| e.kind == "synth.poly"));
    assert!(!catalog.engines.iter().any(|e| e.kind == "drum.kit"));
    assert_eq!(catalog.families.len(), 4);

    let pm_payload = host
        .call_tool(
            TOOL_PATCH_V2_LIST_ENGINES,
            json!({ "family": "physical_modeling" }),
        )
        .unwrap();
    let pm_catalog: EngineCatalog = serde_json::from_value(pm_payload).unwrap();
    assert!(pm_catalog.total_engines >= 2);
    assert!(
        pm_catalog
            .engines
            .iter()
            .all(|e| e.family == EngineFamily::PhysicalModeling)
    );

    assert_eq!(
        classify_engine_family("synth.wavetable"),
        EngineFamily::Wavetable
    );
    assert_eq!(classify_engine_family("synth.fm4"), EngineFamily::Fm);
    assert_eq!(
        classify_engine_family("synth.pluck"),
        EngineFamily::PhysicalModeling
    );
    assert_eq!(
        classify_engine_family("synth.poly"),
        EngineFamily::Subtractive
    );
}

#[test]
fn m8_match_audio_fits_physical_modeling_and_subtractive_deterministically() {
    let mut host = build_empty_host();

    let mut pluck_params = BTreeMap::new();
    pluck_params.insert(
        "damping".to_string(),
        ParamValue::Float(FiniteF64::new(0.28).unwrap()),
    );
    pluck_params.insert(
        "brightness".to_string(),
        ParamValue::Float(FiniteF64::new(0.80).unwrap()),
    );
    pluck_params.insert(
        "decay_factor".to_string(),
        ParamValue::Float(FiniteF64::new(0.991).unwrap()),
    );
    pluck_params.insert(
        "gain".to_string(),
        ParamValue::Float(FiniteF64::new(0.85).unwrap()),
    );
    let pluck_audio = render_synth_target("synth.pluck", &pluck_params, 60, 0.55, 22_050);

    let handle_a = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": pluck_audio,
                "sample_rate_hz": 22_050,
                "seed": 77,
                "max_budget_evals": 18,
                "top_k_engines": 3,
                "note_pitch_override": 60,
                "render_duration_secs": 0.55
            }),
        )
        .unwrap();
    let job_id_a = handle_a["jobId"].as_str().unwrap().to_string();
    let finished_a = poll_job_to_completion(&mut host, &job_id_a);
    assert_eq!(finished_a["state"], "succeeded");
    let res_a: MatchAudioResult = serde_json::from_value(finished_a["result"].clone()).unwrap();
    assert_ne!(res_a.domain_diagnostic.domain_fit, DomainFit::OutOfDomain);
    assert!(res_a.best_distance < 0.35);
    assert!(res_a.total_evaluations <= 18);

    let handle_a2 = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": pluck_audio,
                "sample_rate_hz": 22_050,
                "seed": 77,
                "max_budget_evals": 18,
                "top_k_engines": 3,
                "note_pitch_override": 60,
                "render_duration_secs": 0.55
            }),
        )
        .unwrap();
    let finished_a2 = poll_job_to_completion(&mut host, handle_a2["jobId"].as_str().unwrap());
    let res_a2: MatchAudioResult = serde_json::from_value(finished_a2["result"].clone()).unwrap();
    assert_eq!(res_a.best_engine_kind, res_a2.best_engine_kind);
    assert_eq!(res_a.best_params, res_a2.best_params);
    assert!((res_a.best_distance - res_a2.best_distance).abs() < 1e-12);

    let mut pad_params = BTreeMap::new();
    pad_params.insert(
        "waveform".to_string(),
        ParamValue::Enum(NonEmptyString::new("saw").unwrap()),
    );
    pad_params.insert(
        "attack_ms".to_string(),
        ParamValue::Float(FiniteF64::new(180.0).unwrap()),
    );
    pad_params.insert(
        "cutoff_hz".to_string(),
        ParamValue::Float(FiniteF64::new(1_200.0).unwrap()),
    );
    pad_params.insert(
        "sustain".to_string(),
        ParamValue::Float(FiniteF64::new(0.90).unwrap()),
    );
    pad_params.insert(
        "gain".to_string(),
        ParamValue::Float(FiniteF64::new(0.85).unwrap()),
    );
    let pad_audio = render_synth_target("synth.pad", &pad_params, 60, 0.60, 22_050);

    let handle_b = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": pad_audio,
                "sample_rate_hz": 22_050,
                "seed": 99,
                "max_budget_evals": 18,
                "top_k_engines": 3,
                "note_pitch_override": 60,
                "render_duration_secs": 0.60
            }),
        )
        .unwrap();
    let finished_b = poll_job_to_completion(&mut host, handle_b["jobId"].as_str().unwrap());
    assert_eq!(finished_b["state"], "succeeded");
    let res_b: MatchAudioResult = serde_json::from_value(finished_b["result"].clone()).unwrap();
    assert_eq!(res_b.best_engine_family, EngineFamily::Subtractive);
    assert_ne!(res_b.domain_diagnostic.domain_fit, DomainFit::OutOfDomain);
    assert!(res_b.best_distance < 0.35);
}

#[test]
fn m8_match_audio_reports_honest_out_of_domain_diagnostics_for_noise() {
    let mut host = build_empty_host();
    let mut state = 0x1234_5678_9ABC_DEF0_u64;
    let mut noise = Vec::with_capacity(11_025);
    for _ in 0..11_025 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let sample = ((z >> 11) as f64 / ((1u64 << 53) as f64) * 2.0 - 1.0) * 0.4;
        noise.push(sample as f32);
    }

    let handle = host
        .call_tool(
            TOOL_PATCH_V2_MATCH_AUDIO,
            json!({
                "reference_samples": noise,
                "sample_rate_hz": 22_050,
                "seed": 11,
                "max_budget_evals": 12,
                "top_k_engines": 2,
                "render_duration_secs": 0.45
            }),
        )
        .unwrap();
    let finished = poll_job_to_completion(&mut host, handle["jobId"].as_str().unwrap());
    assert_eq!(finished["state"], "succeeded");
    let res: MatchAudioResult = serde_json::from_value(finished["result"].clone()).unwrap();
    assert_eq!(res.domain_diagnostic.domain_fit, DomainFit::OutOfDomain);
    assert!(!res.domain_diagnostic.reasons.is_empty());
    assert!(!res.domain_diagnostic.suggested_next_steps.is_empty());
}

#[test]
fn m8_match_audio_supports_cancellation_and_single_step_undoable_apply() {
    let registry = DspNodeRegistry::new();
    let token = CancellationToken::new();
    token.cancel();
    let options = MatchAudioOptions {
        sample_rate_hz: 22_050,
        seed: 5,
        max_budget_evals: 12,
        top_k_engines: 2,
        allowed_families: Vec::new(),
        note_pitch_override: Some(60),
        note_velocity: 100,
        render_duration_secs: Some(0.4),
        apply_to_track_id: None,
    };
    let cancel_err = run_multi_engine_patch_match(
        &[0.1_f32; 4096],
        SampleRate::new(22_050).unwrap(),
        &registry,
        &options,
        Some(&token),
        None,
    );
    assert!(cancel_err.is_err());

    let mut host = build_empty_host();
    let created = host
        .call_tool("daw_upsert_track", json!({ "name": "LeadTarget" }))
        .unwrap();
    let track_id_raw = created["track_id"].as_u64().unwrap();
    let track_id = unbound_daw_core::id::TrackId::new(track_id_raw);
    let before_patch = host
        .working_snapshot(ExecutionMode::Commit)
        .tracks
        .get(&track_id)
        .unwrap()
        .patch
        .clone();

    let mut alloc = IdAllocator::new();
    let mut params = BTreeMap::new();
    params.insert(
        "gain".to_string(),
        ParamValue::Float(FiniteF64::new(0.8).unwrap()),
    );
    let new_patch = build_single_instrument_patch("synth.pluck", &params, &mut alloc).unwrap();
    let applied = apply_matched_patch_to_track(
        &mut host,
        track_id,
        new_patch.clone(),
        None,
        ExecutionMode::Commit,
    )
    .unwrap();
    assert_eq!(applied["mode"], "commit");
    assert!(applied["outcome"].get("revision").is_some());
    assert_eq!(
        host.working_snapshot(ExecutionMode::Commit)
            .tracks
            .get(&track_id)
            .unwrap()
            .patch,
        new_patch
    );

    let _ = host.call_tool("daw_history_undo", json!({})).unwrap();
    assert_eq!(
        host.working_snapshot(ExecutionMode::Commit)
            .tracks
            .get(&track_id)
            .unwrap()
            .patch,
        before_patch
    );
}

#[test]
fn m8_verify_playability_passes_clean_patch_and_rejects_silent_patch() {
    let mut host = build_empty_host();
    let clean_payload = host
        .call_tool(
            TOOL_PATCH_V2_VERIFY_PLAYABILITY,
            json!({
                "engine_kind": "synth.poly",
                "params": {
                    "waveform": { "type": "enum", "value": "saw" },
                    "attack_ms": { "type": "float", "value": 8.0 },
                    "release_ms": { "type": "float", "value": 120.0 },
                    "gain": { "type": "float", "value": 0.45 }
                },
                "sample_rate_hz": 22_050,
                "seed": 1
            }),
        )
        .unwrap();
    let clean: PlayabilityReport = serde_json::from_value(clean_payload).unwrap();
    assert_eq!(clean.checks_total, 8);
    assert!(
        clean.passed,
        "expected clean synth.poly to pass playability, findings: {:?}",
        clean.summary_findings
    );

    let silent_payload = host
        .call_tool(
            TOOL_PATCH_V2_VERIFY_PLAYABILITY,
            json!({
                "engine_kind": "synth.poly",
                "params": {
                    "gain": { "type": "float", "value": 0.0 }
                },
                "sample_rate_hz": 22_050,
                "seed": 1
            }),
        )
        .unwrap();
    let silent: PlayabilityReport = serde_json::from_value(silent_payload).unwrap();
    assert!(!silent.passed);
    assert!(!silent.summary_findings.is_empty());
}

#[test]
fn m8_capability_registry_and_schema_contracts() {
    let registry = build_daw_mcp_capability_registry();
    assert_eq!(
        capability_risk_for("daw.patch_v2_list_engines"),
        CommandRisk::ReadOnly
    );
    assert_eq!(
        capability_risk_for("daw.patch_v2_verify_playability"),
        CommandRisk::ReadOnly
    );
    assert_eq!(
        capability_risk_for("daw.patch_v2_match_audio"),
        CommandRisk::Mutating
    );
    assert_eq!(
        capability_execution_mode_for("daw.patch_v2_list_engines"),
        CapabilityExecutionMode::Sync
    );
    assert_eq!(
        capability_execution_mode_for("daw.patch_v2_verify_playability"),
        CapabilityExecutionMode::Sync
    );
    assert_eq!(
        capability_execution_mode_for("daw.patch_v2_match_audio"),
        CapabilityExecutionMode::AsyncJob
    );

    for canonical in [
        "daw.patch_v2_list_engines",
        "daw.patch_v2_match_audio",
        "daw.patch_v2_verify_playability",
    ] {
        let spec = registry.get(canonical).expect(canonical);
        assert_eq!(
            spec.input_schema.get("additionalProperties"),
            Some(&json!(false)),
            "schema for {canonical} must disallow additionalProperties"
        );
    }
}
