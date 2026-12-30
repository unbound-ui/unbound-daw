use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::id::TrackId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::*;

fn empty_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("ExpressionMapsTestProject")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

#[test]
fn all_five_orchestral_presets_validate_and_are_complete() -> Result<(), ExpressionMapError> {
    let presets = build_builtin_presets();
    assert_eq!(presets.len(), 5);
    for section in OrchestralSectionPreset::ALL {
        let preset = presets
            .get(section.preset_id())
            .ok_or(ExpressionMapError::EmptyPresetId)?;
        preset.validate()?;
        assert!(!preset.groups.is_empty());
        assert!(preset.groups.len() <= MAX_MUTUAL_EXCLUSION_GROUPS);
        assert!(preset.slots.len() >= 6);
    }
    let strings = build_strings_preset();
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "sustain")
    );
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "legato")
    );
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "spiccato")
    );
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "pizzicato")
    );
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "tremolo")
    );
    assert!(
        strings
            .slots
            .values()
            .any(|s| s.score_symbol_key == "col_legno")
    );
    Ok(())
}

#[test]
fn mutual_exclusion_group_bounds_and_algebra_work() -> Result<(), ExpressionMapError> {
    assert_eq!(ArticulationGroupId::new(0)?, ArticulationGroupId(0));
    assert_eq!(ArticulationGroupId::new(7)?, ArticulationGroupId(7));
    assert!(matches!(
        ArticulationGroupId::new(8),
        Err(ExpressionMapError::GroupIdOutOfRange {
            group_id: 8,
            max_exclusive: 8
        })
    ));

    let preset = build_strings_preset();
    let group0 = ArticulationGroupId(0);

    assert_eq!(preset.resolve_effective_slot(group0, None, &[]), Some(1));
    assert_eq!(preset.resolve_effective_slot(group0, Some(2), &[]), Some(2));
    assert_eq!(
        preset.resolve_effective_slot(group0, Some(2), &[4, 3]),
        Some(3)
    );
    assert_eq!(
        preset.resolve_effective_slot(group0, Some(2), &[9, 3]),
        Some(9)
    );
    assert_eq!(
        preset.resolve_effective_slot(group0, Some(2), &[21]),
        Some(2)
    );
    Ok(())
}

#[test]
fn trigger_action_and_midi_range_validation() {
    assert_eq!(
        TriggerAction::KeyswitchNote {
            pitch: 24,
            velocity: 100,
            latch: true
        }
        .validate(),
        Ok(())
    );
    assert!(matches!(
        TriggerAction::KeyswitchNote {
            pitch: 128,
            velocity: 100,
            latch: true
        }
        .validate(),
        Err(ExpressionMapError::InvalidMidiValue { value: 128, .. })
    ));
    assert!(matches!(
        TriggerAction::ControlChange {
            controller: 32,
            value: 200
        }
        .validate(),
        Err(ExpressionMapError::InvalidMidiValue { value: 200, .. })
    ));
    assert!(matches!(
        TriggerAction::ProgramChange {
            bank_msb: Some(128),
            bank_lsb: None,
            program: 0
        }
        .validate(),
        Err(ExpressionMapError::InvalidMidiValue { value: 128, .. })
    ));
    assert!(matches!(
        TriggerAction::MidiChannelRoute { channel: 16 }.validate(),
        Err(ExpressionMapError::InvalidMidiChannel {
            channel: 16,
            max: 15
        })
    ));
}

#[test]
fn lookahead_unit_conversions_and_bounds() -> Result<(), ExpressionMapError> {
    let ms = LookaheadUnit::Milliseconds(50.0);
    assert!((ms.to_ms(48_000.0, 120.0, 960)? - 50.0).abs() <= 1e-12);

    let samples = LookaheadUnit::Samples(480);
    assert!((samples.to_ms(48_000.0, 120.0, 960)? - 10.0).abs() <= 1e-12);

    let ticks = LookaheadUnit::Ticks(960);
    assert!((ticks.to_ms(48_000.0, 120.0, 960)? - 500.0).abs() <= 1e-12);

    assert!(matches!(
        LookaheadUnit::Milliseconds(-1.0).validate("test.ms"),
        Err(ExpressionMapError::NegativeValue { .. })
    ));
    assert!(matches!(
        LookaheadUnit::Milliseconds(f64::NAN).validate("test.ms"),
        Err(ExpressionMapError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn dynamic_crossfade_velocity_mapping() -> Result<(), ExpressionMapError> {
    let rule = DynamicCrossfadeRule {
        enable_velocity_to_cc1: true,
        enable_velocity_to_cc11: true,
        cc1_gamma: 1.0,
        cc11_floor: 27,
        cc11_ceil: 127,
        cc21_vibrato_default: Some(64),
    };
    rule.validate()?;
    assert_eq!(rule.map_velocity_to_cc1(0), Some(0));
    assert_eq!(rule.map_velocity_to_cc1(127), Some(127));
    assert_eq!(rule.map_velocity_to_cc11(0), Some(27));
    assert_eq!(rule.map_velocity_to_cc11(127), Some(127));

    let bad = DynamicCrossfadeRule {
        cc11_floor: 100,
        cc11_ceil: 50,
        ..rule
    };
    assert!(matches!(
        bad.validate(),
        Err(ExpressionMapError::InvalidCc11Range {
            floor: 100,
            ceil: 50
        })
    ));
    Ok(())
}

#[test]
fn determinism_100_iterations_and_roundtrip_persistence() -> Result<(), Box<dyn std::error::Error>>
{
    let mut state = ExpressionMapsStudioState::default_with_builtin_presets();
    let mut active_directions = BTreeMap::new();
    active_directions.insert(ArticulationGroupId(0), 2);
    state.track_bindings.insert(
        TrackId::new(1),
        TrackExpressionMapBinding {
            preset_id: OrchestralSectionPreset::StringsSoloAndEnsemble
                .preset_id()
                .to_string(),
            enabled: true,
            active_direction_slots: active_directions,
            track_lookahead_override_ms: Some(12.5),
        },
    );
    state.refresh_checksum()?;

    let baseline_json = encode_expression_maps_json(&state)?;
    let baseline_checksum = state.compute_checksum()?;
    for _ in 0..100 {
        let encoded = encode_expression_maps_json(&state)?;
        let checksum = state.compute_checksum()?;
        assert_eq!(encoded, baseline_json);
        assert_eq!(checksum, baseline_checksum);
    }

    let mut project = empty_project()?;
    assert_eq!(load_expression_maps_from_project(&project)?, None);
    let default_loaded = load_or_default_expression_maps_from_project(&project)?;
    assert_eq!(default_loaded.presets.len(), 5);

    save_expression_maps_to_project(&mut project, &state)?;
    let project_json = serde_json::to_string(&project)?;
    let restored: Project = serde_json::from_str(&project_json)?;
    let loaded = load_expression_maps_from_project(&restored)?;
    assert_eq!(loaded, Some(state));
    Ok(())
}

#[test]
fn legacy_v0_recovery_and_corrupt_json_zero_panic() -> Result<(), Box<dyn std::error::Error>> {
    let legacy_json = r#"{"global_lookahead_enabled":false,"presets":{},"track_bindings":{}}"#;
    let recovered = decode_expression_maps_json(legacy_json)?;
    assert_eq!(
        recovered.schema_version,
        EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION
    );
    assert!(!recovered.global_lookahead_enabled);
    assert_eq!(recovered.presets.len(), 5);
    assert_eq!(recovered.checksum_fnv1a, recovered.compute_checksum()?);

    assert!(matches!(
        decode_expression_maps_json("{not valid json"),
        Err(ExpressionMapError::SerializationFailed { .. })
    ));

    let future_json = r#"{"schema_version":99,"global_lookahead_enabled":true,"presets":{},"track_bindings":{},"checksum_fnv1a":0}"#;
    assert!(matches!(
        decode_expression_maps_json(future_json),
        Err(ExpressionMapError::UnsupportedSchemaVersion { version: 99 })
    ));

    let valid = ExpressionMapsStudioState::default_with_builtin_presets();
    let encoded = encode_expression_maps_json(&valid)?;
    let tampered = encoded.replace(
        "\"global_lookahead_enabled\":true",
        "\"global_lookahead_enabled\":false",
    );
    assert!(matches!(
        decode_expression_maps_json(&tampered),
        Err(ExpressionMapError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/expression_map_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates completeness policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates completeness policy (i)"
            );
        }
    }
    assert_eq!(checked_files, 6);
    Ok(())
}
