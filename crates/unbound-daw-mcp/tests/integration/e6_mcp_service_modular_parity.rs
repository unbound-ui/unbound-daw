use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::id::{AudioAssetId, AudioClipId};
use unbound_daw_core::model::{GainDb, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{
    AudioStretchMode, StretchRatioMilli, TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, RoundingMode, SampleRate, Tick, TickDuration, TimeSignature,
};
use unbound_daw_dsp::{TempoIntegrator, build_demo_project};
use unbound_daw_mcp::{
    ExportAcousticSummary, McpSessionHost, PreviewAcousticComparison, RESOURCE_PROJECT_SNAPSHOT,
    RESOURCE_PROJECT_TRACKS, RESOURCE_TELEMETRY_LAST_REPORT, TelemetryRenderOutcome,
};

fn build_demo_project_with_tempo_and_stretched_audio() -> Project {
    let mut project = (*build_demo_project().unwrap()).clone();
    project.tempo_map = Some(
        TempoMap::new(
            vec![
                TempoPoint {
                    tick: Tick::new(0),
                    bpm_milli: BpmMilli::new(120_000).unwrap(),
                    curve: TempoCurve::Linear,
                },
                TempoPoint {
                    tick: Tick::new(960),
                    bpm_milli: BpmMilli::new(180_000).unwrap(),
                    curve: TempoCurve::Step,
                },
            ],
            vec![TimeSignaturePoint {
                tick: Tick::new(0),
                time_signature: TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
            }],
        )
        .unwrap(),
    );

    let asset_id = AudioAssetId::new(900);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("Loop.wav").unwrap(),
            relative_path: "audio/loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 48_000,
            content_fnv1a_64: 0x1234_5678,
            extra_fields: BTreeMap::new(),
        },
    );

    let first_track_id = *project.tracks.keys().next().unwrap();
    let track = project.tracks.get_mut(&first_track_id).unwrap();
    let clip_id = AudioClipId::new(901);
    track.audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("Loop").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(960).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::new(1250).unwrap(),
            source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
            extra_fields: BTreeMap::new(),
        },
    );
    project.id_allocator.ensure_above(1000).unwrap();
    project
}

#[test]
fn telemetry_and_preview_comparison_use_export_acoustic_summary_single_source() {
    let project = build_demo_project_with_tempo_and_stretched_audio();
    let first_track_id = *project.tracks.keys().next().unwrap();
    let expected_integrator = TempoIntegrator::compile(
        project.tempo_map.clone().unwrap(),
        SampleRate::new(48_000).unwrap(),
    )
    .unwrap();
    let expected_frames = usize::try_from(
        expected_integrator
            .tick_to_sample(Tick::new(1920), RoundingMode::Nearest)
            .unwrap()
            .get(),
    )
    .unwrap();

    let mut host = McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap();

    let raw = host
        .call_tool(
            "daw_render_telemetry",
            json!({
                "target": "current",
                "sample_rate_hz": 48000,
                "seed": 7,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": { "profile": "clean_mix" }
            }),
        )
        .unwrap();
    let outcome: TelemetryRenderOutcome = serde_json::from_value(raw).unwrap();
    let expected_summary =
        ExportAcousticSummary::from_detailed_report(&outcome.report, &outcome.verdict);
    assert_eq!(outcome.export_summary, expected_summary);
    assert_eq!(
        outcome.compact_loudness,
        expected_summary.format_compact_loudness()
    );
    assert_eq!(outcome.export_summary.frame_count, expected_frames);
    assert_eq!(outcome.export_summary.sample_rate_hz, 48_000);

    let last_res = host.read_resource(RESOURCE_TELEMETRY_LAST_REPORT).unwrap();
    assert_eq!(last_res["available"], true);
    let last_outcome: TelemetryRenderOutcome =
        serde_json::from_value(last_res["last_report"].clone()).unwrap();
    assert_eq!(last_outcome, outcome);

    host.call_tool(
        "daw_set_track_mix",
        json!({
            "track_id": first_track_id.get(),
            "gain_db": -3.0,
            "mode": "preview",
            "label": "Trim lead"
        }),
    )
    .unwrap();

    let cmp_raw = host
        .call_tool(
            "daw_compare_preview_acoustics",
            json!({
                "sample_rate_hz": 48000,
                "seed": 7,
                "start_tick": 0,
                "end_tick": 1920,
                "policy": { "profile": "clean_mix" }
            }),
        )
        .unwrap();
    let cmp: PreviewAcousticComparison = serde_json::from_value(cmp_raw).unwrap();
    assert_eq!(
        cmp.baseline_export_summary,
        ExportAcousticSummary::from_detailed_report(&cmp.baseline_a, &cmp.baseline_verdict)
    );
    assert_eq!(
        cmp.candidate_export_summary,
        ExportAcousticSummary::from_detailed_report(&cmp.candidate_b, &cmp.candidate_verdict)
    );
    assert_eq!(cmp.candidate_export_summary.frame_count, expected_frames);
}

#[test]
fn resources_expose_effective_tempo_map_and_audio_clip_stretch_metadata() {
    let project = build_demo_project_with_tempo_and_stretched_audio();
    let host = McpSessionHost::from_project(project, HistoryConfig::new(16).unwrap()).unwrap();

    let snapshot_val: Value = host.read_resource(RESOURCE_PROJECT_SNAPSHOT).unwrap();
    assert_eq!(snapshot_val["has_custom_tempo_map"], true);
    let points = snapshot_val["effective_tempo_map"]["tempo_points"]
        .as_array()
        .unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0]["bpm_milli"], 120_000);
    assert_eq!(points[1]["bpm_milli"], 180_000);

    let tracks_val: Value = host.read_resource(RESOURCE_PROJECT_TRACKS).unwrap();
    let track = &tracks_val["tracks"][0];
    assert_eq!(track["audio_clip_count"], 1);
    assert_eq!(track["stretched_audio_clip_count"], 1);
    assert_eq!(track["audio_clips"][0]["stretch_mode"], "wsola");
    assert_eq!(track["audio_clips"][0]["stretch_ratio_milli"], 1250);
    assert_eq!(track["audio_clips"][0]["source_bpm_milli"], 120_000);
}
