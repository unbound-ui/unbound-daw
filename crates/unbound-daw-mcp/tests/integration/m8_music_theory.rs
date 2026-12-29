use serde_json::json;
use unbound_app::{CommandRisk, ExecutionMode as CapabilityExecutionMode};
use unbound_daw_core::bus::HistoryConfig;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_mcp::{
    McpSessionHost, build_daw_mcp_capability_registry, capability_execution_mode_for,
    capability_risk_for,
};

fn build_host() -> McpSessionHost {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("M8 Theory Test").unwrap(), timebase);
    McpSessionHost::from_project(project, HistoryConfig::new(32).unwrap()).unwrap()
}

#[test]
fn capability_registry_registers_m8_music_theory_tools_with_strict_schemas() {
    let registry = build_daw_mcp_capability_registry();
    let expected = [
        "daw.theory_generate_sections",
        "daw.theory_generate_harmony",
        "daw.theory_generate_counterpoint",
        "daw.theory_generate_drum_groove",
    ];
    for canonical in expected {
        let spec = registry
            .get(canonical)
            .unwrap_or_else(|| panic!("missing capability {canonical}"));
        assert_eq!(spec.risk, CommandRisk::Mutating);
        assert_eq!(spec.execution_mode, CapabilityExecutionMode::Sync);
        assert_eq!(capability_risk_for(canonical), CommandRisk::Mutating);
        assert_eq!(
            capability_execution_mode_for(canonical),
            CapabilityExecutionMode::Sync
        );
        assert_eq!(
            spec.input_schema
                .get("additionalProperties")
                .and_then(|v| v.as_bool()),
            Some(false)
        );
    }
}

#[test]
fn theory_generate_sections_is_deterministic_and_supports_dry_run_and_undo() {
    let mut host = build_host();
    let before = host.bus().snapshot();

    let args = json!({
        "genre": "edm",
        "total_bars": 32,
        "bpm": 128.0,
        "time_signature_numerator": 4,
        "time_signature_denominator": 4,
        "seed": 42,
        "dry_run": true
    });
    let preview_a = host
        .call_tool("daw_theory_generate_sections", args.clone())
        .unwrap();
    let preview_b = host
        .call_tool("daw_theory_generate_sections", args)
        .unwrap();
    assert_eq!(preview_a, preview_b);
    assert_eq!(preview_a["dry_run"], json!(true));
    assert_eq!(host.bus().revision(), before.revision);
    assert_eq!(host.bus().snapshot().tracks.len(), before.tracks.len());

    let sections = preview_a["sections"].as_array().unwrap();
    assert!(!sections.is_empty());
    let total_allocated: u64 = sections
        .iter()
        .map(|s| s["bars"].as_u64().unwrap())
        .sum();
    assert_eq!(total_allocated, 32);

    let committed = host
        .call_tool(
            "daw_theory_generate_sections",
            json!({
                "genre": "edm",
                "total_bars": 32,
                "bpm": 128.0,
                "seed": 42,
                "set_loop_region": true
            }),
        )
        .unwrap();
    assert_eq!(committed["dry_run"], json!(false));
    assert_eq!(host.bus().snapshot().tracks.len(), 1);
    assert_eq!(host.bus().snapshot().timebase.bpm_milli.get(), 128_000);
    assert!(host.bus().snapshot().loop_enabled);

    let after_commit = host.bus().snapshot();
    host.call_tool("daw_history_undo", json!({})).unwrap();
    let after_undo = host.bus().snapshot();
    assert_eq!(after_undo.tracks, before.tracks);
    assert_eq!(after_undo.timebase, before.timebase);
    assert_eq!(after_undo.loop_enabled, before.loop_enabled);

    host.call_tool("daw_history_redo", json!({})).unwrap();
    let after_redo = host.bus().snapshot();
    assert_eq!(after_redo.tracks, after_commit.tracks);
    assert_eq!(after_redo.timebase, after_commit.timebase);
}

#[test]
fn theory_generate_harmony_respects_modes_substitutions_and_voice_leading() {
    let mut host = build_host();
    let before = host.bus().snapshot();

    let preview_a = host
        .call_tool(
            "daw_theory_generate_harmony",
            json!({
                "key": "D",
                "mode": "dorian",
                "bars": 8,
                "style": "jazz",
                "allow_secondary_dominants": true,
                "allow_tritone_substitution": true,
                "min_pitch": 48,
                "max_pitch": 76,
                "seed": 777,
                "dry_run": true
            }),
        )
        .unwrap();
    let preview_b = host
        .call_tool(
            "daw_theory_generate_harmony",
            json!({
                "key": "D",
                "mode": "dorian",
                "bars": 8,
                "style": "jazz",
                "allow_secondary_dominants": true,
                "allow_tritone_substitution": true,
                "min_pitch": 48,
                "max_pitch": 76,
                "seed": 777,
                "dry_run": true
            }),
        )
        .unwrap();
    assert_eq!(preview_a, preview_b);
    assert_eq!(host.bus().revision(), before.revision);

    let notes = preview_a["notes"].as_array().unwrap();
    assert!(!notes.is_empty());
    for note in notes {
        let p = note["pitch"].as_u64().unwrap();
        assert!((48..=76).contains(&p));
    }
    let max_vl = preview_a["max_step_voice_leading_distance"]
        .as_u64()
        .unwrap();
    assert!(max_vl <= 24);

    let committed = host
        .call_tool(
            "daw_theory_generate_harmony",
            json!({
                "key": "D",
                "mode": "dorian",
                "bars": 8,
                "style": "jazz",
                "allow_secondary_dominants": true,
                "allow_tritone_substitution": true,
                "min_pitch": 48,
                "max_pitch": 76,
                "seed": 777
            }),
        )
        .unwrap();
    assert_eq!(committed["dry_run"], json!(false));
    assert_eq!(host.bus().snapshot().tracks.len(), 1);

    let after_commit = host.bus().snapshot();
    host.call_tool("daw_history_undo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().tracks, before.tracks);
    host.call_tool("daw_history_redo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().tracks, after_commit.tracks);
}

#[test]
fn theory_generate_counterpoint_has_zero_parallel_fifths_or_octaves_and_respects_range() {
    let mut host = build_host();
    let harmony = host
        .call_tool(
            "daw_theory_generate_harmony",
            json!({
                "key": "C",
                "mode": "major",
                "bars": 8,
                "style": "pop",
                "seed": 101
            }),
        )
        .unwrap();
    let harmony_track_id = harmony["track_id"].as_u64().unwrap();
    let harmony_clip_id = harmony["clip_id"].as_u64().unwrap();

    for (role, min_p, max_p) in [
        ("melody", 60_u64, 84_u64),
        ("counter_melody", 52_u64, 74_u64),
        ("bassline", 36_u64, 52_u64),
    ] {
        let before = host.bus().snapshot();
        let preview_a = host
            .call_tool(
                "daw_theory_generate_counterpoint",
                json!({
                    "role": role,
                    "key": "C",
                    "scale_mode": "major",
                    "harmony_track_id": harmony_track_id,
                    "harmony_clip_id": harmony_clip_id,
                    "min_pitch": min_p,
                    "max_pitch": max_p,
                    "max_tension_ratio": 0.25,
                    "seed": 2026,
                    "dry_run": true
                }),
            )
            .unwrap();
        let preview_b = host
            .call_tool(
                "daw_theory_generate_counterpoint",
                json!({
                    "role": role,
                    "key": "C",
                    "scale_mode": "major",
                    "harmony_track_id": harmony_track_id,
                    "harmony_clip_id": harmony_clip_id,
                    "min_pitch": min_p,
                    "max_pitch": max_p,
                    "max_tension_ratio": 0.25,
                    "seed": 2026,
                    "dry_run": true
                }),
            )
            .unwrap();
        assert_eq!(preview_a, preview_b);
        assert_eq!(preview_a["parallel_violations"], json!(0));
        assert_eq!(host.bus().revision(), before.revision);

        let notes = preview_a["notes"].as_array().unwrap();
        assert!(!notes.is_empty());
        for note in notes {
            let p = note["pitch"].as_u64().unwrap();
            assert!((min_p..=max_p).contains(&p));
        }

        let committed = host
            .call_tool(
                "daw_theory_generate_counterpoint",
                json!({
                    "role": role,
                    "key": "C",
                    "scale_mode": "major",
                    "harmony_track_id": harmony_track_id,
                    "harmony_clip_id": harmony_clip_id,
                    "min_pitch": min_p,
                    "max_pitch": max_p,
                    "max_tension_ratio": 0.25,
                    "seed": 2026
                }),
            )
            .unwrap();
        assert_eq!(committed["parallel_violations"], json!(0));
        host.call_tool("daw_history_undo", json!({})).unwrap();
        assert_eq!(host.bus().snapshot().tracks, before.tracks);
        host.call_tool("daw_history_redo", json!({})).unwrap();
    }

    let inline = host
        .call_tool(
            "daw_theory_generate_counterpoint",
            json!({
                "role": "melody",
                "key": "A",
                "scale_mode": "minor",
                "chord_progression": [
                    { "root": "A", "quality": "minor7", "bars": 2 },
                    { "root": "D", "quality": "minor7", "bars": 2 },
                    { "root": "E", "quality": "dominant7", "bars": 2 }
                ],
                "seed": 99,
                "dry_run": true
            }),
        )
        .unwrap();
    assert_eq!(inline["parallel_violations"], json!(0));
    assert!(inline["note_count"].as_u64().unwrap() > 0);
}

#[test]
fn theory_generate_drum_groove_uses_valid_drum_kit_pitches_ghost_notes_and_fills() {
    let mut host = build_host();
    let before = host.bus().snapshot();
    let valid_pitches = [36_u64, 37, 38, 39, 41, 42, 45, 46, 48, 51];

    let preview_a = host
        .call_tool(
            "daw_theory_generate_drum_groove",
            json!({
                "style": "funk",
                "bars": 8,
                "swing": 0.2,
                "syncopation": 0.5,
                "ghost_note_density": 0.6,
                "fill_bars": [4, 8],
                "seed": 31415,
                "dry_run": true
            }),
        )
        .unwrap();
    let preview_b = host
        .call_tool(
            "daw_theory_generate_drum_groove",
            json!({
                "style": "funk",
                "bars": 8,
                "swing": 0.2,
                "syncopation": 0.5,
                "ghost_note_density": 0.6,
                "fill_bars": [4, 8],
                "seed": 31415,
                "dry_run": true
            }),
        )
        .unwrap();
    assert_eq!(preview_a, preview_b);
    assert_eq!(host.bus().revision(), before.revision);
    assert!(preview_a["ghost_note_count"].as_u64().unwrap() > 0);
    assert!(preview_a["fill_note_count"].as_u64().unwrap() > 0);

    for note in preview_a["notes"].as_array().unwrap() {
        let p = note["pitch"].as_u64().unwrap();
        assert!(
            valid_pitches.contains(&p),
            "unexpected drum pitch {p}"
        );
    }

    let committed = host
        .call_tool(
            "daw_theory_generate_drum_groove",
            json!({
                "style": "funk",
                "bars": 8,
                "swing": 0.2,
                "syncopation": 0.5,
                "ghost_note_density": 0.6,
                "fill_bars": [4, 8],
                "seed": 31415
            }),
        )
        .unwrap();
    assert_eq!(committed["dry_run"], json!(false));
    assert_eq!(host.bus().snapshot().tracks.len(), 1);

    let after_commit = host.bus().snapshot();
    host.call_tool("daw_history_undo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().tracks, before.tracks);
    host.call_tool("daw_history_redo", json!({})).unwrap();
    assert_eq!(host.bus().snapshot().tracks, after_commit.tracks);
}

#[test]
fn music_theory_tools_reject_invalid_params_and_unknown_fields_without_side_effects() {
    let mut host = build_host();
    let rev = host.bus().revision();

    assert!(
        host.call_tool(
            "daw_theory_generate_sections",
            json!({
                "genre": "pop",
                "total_bars": 2,
                "seed": 1
            }),
        )
        .is_err()
    );
    assert!(
        host.call_tool(
            "daw_theory_generate_sections",
            json!({
                "genre": "pop",
                "total_bars": 16,
                "seed": 1,
                "unknown_extra_field": true
            }),
        )
        .is_err()
    );
    assert!(
        host.call_tool(
            "daw_theory_generate_harmony",
            json!({
                "key": "H#",
                "bars": 4,
                "seed": 1
            }),
        )
        .is_err()
    );
    assert!(
        host.call_tool(
            "daw_theory_generate_counterpoint",
            json!({
                "role": "melody",
                "key": "C",
                "min_pitch": 80,
                "max_pitch": 60,
                "seed": 1
            }),
        )
        .is_err()
    );
    assert!(
        host.call_tool(
            "daw_theory_generate_drum_groove",
            json!({
                "style": "pop",
                "bars": 4,
                "fill_bars": [9],
                "seed": 1
            }),
        )
        .is_err()
    );
    assert_eq!(host.bus().revision(), rev);
    assert!(host.bus().snapshot().tracks.is_empty());
}
