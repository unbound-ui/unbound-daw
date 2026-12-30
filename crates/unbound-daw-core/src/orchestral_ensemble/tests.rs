use std::collections::BTreeSet;

use crate::id::TrackId;
use crate::model::Project;
use crate::patch::{NonEmptyString, StaticNodeRegistry};
use crate::persistence::{decode_json, encode_json};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::catalog::{
    InstrumentFamily, PitchZoneStatus, builtin_instrument_catalog, find_instrument_spec,
    instruments_by_family,
};
use super::commands::{
    OrchestralEnsembleCommand, OrchestralEnsembleHistory, apply_ensemble_command,
};
use super::layout::{
    STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS,
    SeatingLayoutStyle, apply_seating_layout, clamp_stage_position, default_stage_position,
};
use super::presets::{builtin_orchestral_presets, find_orchestral_preset};
use super::state::{
    ORCHESTRAL_CONDUCTOR_EXTENSION_KEY, OrchestralEnsembleError, OrchestralEnsembleState,
    SectionSlot, clear_ensemble_from_project, load_ensemble_from_project, save_ensemble_to_project,
};

fn build_test_project() -> Result<Project, String> {
    let name = NonEmptyString::new("交响乐团测试工程").map_err(|err| err.to_string())?;
    let bpm = BpmMilli::new(120_000).map_err(|err| err.to_string())?;
    let time_sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|err| err.to_string())?;
    Ok(Project::new(name, Timebase::new(bpm, time_sig)))
}

#[test]
fn catalog_covers_all_four_families_with_at_least_24_instruments() {
    let catalog = builtin_instrument_catalog();
    assert!(catalog.len() >= 24);
    assert!(!instruments_by_family(InstrumentFamily::Strings).is_empty());
    assert!(!instruments_by_family(InstrumentFamily::Woodwinds).is_empty());
    assert!(!instruments_by_family(InstrumentFamily::Brass).is_empty());
    assert!(!instruments_by_family(InstrumentFamily::Percussion).is_empty());

    let mut unique_ids = BTreeSet::new();
    for spec in catalog {
        assert!(unique_ids.insert(spec.id.as_str()));
        assert!(!spec.display_name_zh.trim().is_empty());
    }
}

#[test]
fn catalog_range_invariants_hold_for_every_instrument() {
    for spec in builtin_instrument_catalog() {
        assert!(spec.playable_min <= spec.safe_min);
        assert!(spec.safe_min <= spec.safe_max);
        assert!(spec.safe_max <= spec.playable_max);
        assert!(spec.playable_max <= 127);
        assert!(spec.default_players >= 1);
        assert!(spec.default_desks >= 1);
        assert!(spec.default_desks <= spec.default_players);
    }
}

#[test]
fn pitch_zone_classification_distinguishes_all_five_zones() -> Result<(), String> {
    let horn = find_instrument_spec("french_horn_f").ok_or("缺少圆号规格")?;
    assert_eq!(
        horn.classify_sounding_pitch(horn.playable_min - 1),
        PitchZoneStatus::OutOfRangeLow
    );
    assert_eq!(
        horn.classify_sounding_pitch(horn.playable_min),
        PitchZoneStatus::ExtremeLowWarning
    );
    assert_eq!(
        horn.classify_sounding_pitch(horn.safe_min),
        PitchZoneStatus::Safe
    );
    assert_eq!(
        horn.classify_sounding_pitch(horn.safe_max),
        PitchZoneStatus::Safe
    );
    assert_eq!(
        horn.classify_sounding_pitch(horn.playable_max),
        PitchZoneStatus::ExtremeHighWarning
    );
    assert_eq!(
        horn.classify_sounding_pitch(horn.playable_max + 1),
        PitchZoneStatus::OutOfRangeHigh
    );
    assert!(!PitchZoneStatus::OutOfRangeLow.is_playable());
    assert!(!PitchZoneStatus::OutOfRangeHigh.is_playable());
    assert!(PitchZoneStatus::Safe.is_playable());
    Ok(())
}

#[test]
fn transposing_instruments_roundtrip_without_error() -> Result<(), String> {
    let transposing_ids = [
        ("clarinet_bb", -2i8),
        ("trumpet_bb", -2i8),
        ("french_horn_f", -7i8),
        ("english_horn", -7i8),
        ("piccolo", 12i8),
        ("contrabass", -12i8),
        ("contrabassoon", -12i8),
        ("bass_clarinet", -14i8),
        ("celesta", 12i8),
    ];

    for (instrument_id, expected_semitones) in transposing_ids {
        let spec = find_instrument_spec(instrument_id).ok_or("缺少移调乐器规格")?;
        assert_eq!(spec.transposition_semitones, expected_semitones);
        let written = 60u8;
        let sounding = spec
            .written_to_sounding(written)
            .map_err(|err| err.to_string())?;
        assert_eq!(i16::from(sounding), 60 + i16::from(expected_semitones));
        let back_to_written = spec
            .sounding_to_written(sounding)
            .map_err(|err| err.to_string())?;
        assert_eq!(back_to_written, written);
    }
    Ok(())
}

#[test]
fn transposition_out_of_bounds_and_invalid_midi_pitch_return_error() -> Result<(), String> {
    let piccolo = find_instrument_spec("piccolo").ok_or("缺少短笛规格")?;
    assert!(matches!(
        piccolo.written_to_sounding(120),
        Err(OrchestralEnsembleError::TranspositionOutOfBounds { .. })
    ));
    assert!(matches!(
        piccolo.sounding_to_written(5),
        Err(OrchestralEnsembleError::TranspositionOutOfBounds { .. })
    ));
    assert!(matches!(
        piccolo.written_to_sounding(128),
        Err(OrchestralEnsembleError::InvalidMidiPitch { pitch: 128 })
    ));

    let contrabass = find_instrument_spec("contrabass").ok_or("缺少低音提琴规格")?;
    assert!(matches!(
        contrabass.written_to_sounding(6),
        Err(OrchestralEnsembleError::TranspositionOutOfBounds { .. })
    ));
    assert!(matches!(
        contrabass.sounding_to_written(120),
        Err(OrchestralEnsembleError::TranspositionOutOfBounds { .. })
    ));
    assert!(matches!(
        contrabass.sounding_to_written(200),
        Err(OrchestralEnsembleError::InvalidMidiPitch { pitch: 200 })
    ));
    Ok(())
}

#[test]
fn builtin_presets_provide_six_distinct_valid_chinese_templates() -> Result<(), String> {
    let presets = builtin_orchestral_presets();
    assert_eq!(presets.len(), 6);

    let mut seen_preset_ids = BTreeSet::new();
    let mut seen_names = BTreeSet::new();
    for preset in &presets {
        assert!(seen_preset_ids.insert(preset.preset_id.as_str()));
        assert!(seen_names.insert(preset.name_zh.as_str()));
        assert!(!preset.description_zh.trim().is_empty());
        assert!(!preset.sections.is_empty());
        assert!(preset.total_players() > 0);
        let state = OrchestralEnsembleState::from_preset(&preset.preset_id)
            .map_err(|err| err.to_string())?;
        state.validate().map_err(|err| err.to_string())?;
    }
    Ok(())
}

#[test]
fn american_and_german_layouts_mirror_violin_2_and_cello_within_stage_bounds() -> Result<(), String>
{
    let mut state = OrchestralEnsembleState::from_preset("romantic_triple_winds")
        .map_err(|err| err.to_string())?;
    apply_seating_layout(&mut state, SeatingLayoutStyle::American);
    let v2_am = state
        .section("sec_violin_2")
        .ok_or("缺少第二小提琴声部")?
        .stage_x_meters;
    let vc_am = state
        .section("sec_cello")
        .ok_or("缺少大提琴声部")?
        .stage_x_meters;
    assert!(v2_am < 0.0);
    assert!(vc_am > 0.0);
    assert!((v2_am + vc_am).abs() < 1e-6);

    apply_seating_layout(&mut state, SeatingLayoutStyle::German);
    let v2_de = state
        .section("sec_violin_2")
        .ok_or("缺少第二小提琴声部")?
        .stage_x_meters;
    let vc_de = state
        .section("sec_cello")
        .ok_or("缺少大提琴声部")?
        .stage_x_meters;
    assert!((v2_de - vc_am).abs() < 1e-6);
    assert!((vc_de - v2_am).abs() < 1e-6);

    for slot in &state.sections {
        assert!((STAGE_X_MIN_METERS..=STAGE_X_MAX_METERS).contains(&slot.stage_x_meters));
        assert!((STAGE_Y_MIN_METERS..=STAGE_Y_MAX_METERS).contains(&slot.stage_y_meters));
    }
    Ok(())
}

#[test]
fn default_stage_positions_for_all_catalog_instruments_stay_within_bounds() {
    for style in [SeatingLayoutStyle::American, SeatingLayoutStyle::German] {
        for spec in builtin_instrument_catalog() {
            let (x, y) = default_stage_position(&spec.id, style);
            assert!(x.is_finite());
            assert!(y.is_finite());
            assert!((STAGE_X_MIN_METERS..=STAGE_X_MAX_METERS).contains(&x));
            assert!((STAGE_Y_MIN_METERS..=STAGE_Y_MAX_METERS).contains(&y));
        }
    }
}

#[test]
fn clamp_stage_position_clamps_finite_and_rejects_non_finite() -> Result<(), String> {
    let (x, y) =
        clamp_stage_position("sec_violin_1", -99.0, 42.0).map_err(|err| err.to_string())?;
    assert!((x - STAGE_X_MIN_METERS).abs() < 1e-6);
    assert!((y - STAGE_Y_MAX_METERS).abs() < 1e-6);

    assert!(matches!(
        clamp_stage_position("sec_violin_1", f32::NAN, 4.0),
        Err(OrchestralEnsembleError::NonFiniteStageCoordinate { .. })
    ));
    assert!(matches!(
        clamp_stage_position("sec_violin_1", 1.0, f32::INFINITY),
        Err(OrchestralEnsembleError::NonFiniteStageCoordinate { .. })
    ));
    Ok(())
}

#[test]
fn project_extra_fields_json_roundtrip_is_exact() -> Result<(), String> {
    let mut project = build_test_project()?;
    assert!(
        load_ensemble_from_project(&project)
            .map_err(|err| err.to_string())?
            .is_none()
    );

    let mut state = OrchestralEnsembleState::from_preset("hollywood_epic_scoring")
        .map_err(|err| err.to_string())?;
    apply_seating_layout(&mut state, SeatingLayoutStyle::German);
    save_ensemble_to_project(&mut project, &state).map_err(|err| err.to_string())?;
    assert!(
        project
            .extra_fields
            .contains_key(ORCHESTRAL_CONDUCTOR_EXTENSION_KEY)
    );

    let json_text = encode_json(&project).map_err(|err| err.to_string())?;
    let registry = StaticNodeRegistry::new();
    let outcome = decode_json(&json_text, &registry).map_err(|err| err.to_string())?;
    let loaded_state = load_ensemble_from_project(&outcome.project)
        .map_err(|err| err.to_string())?
        .ok_or("反序列化后缺失管弦乐团状态")?;
    assert_eq!(loaded_state, state);

    let direct_json = serde_json::to_string(&project).map_err(|err| err.to_string())?;
    let direct_project: Project =
        serde_json::from_str(&direct_json).map_err(|err| err.to_string())?;
    let direct_loaded = load_ensemble_from_project(&direct_project)
        .map_err(|err| err.to_string())?
        .ok_or("直接反序列化后缺失管弦乐团状态")?;
    assert_eq!(direct_loaded, state);

    assert!(clear_ensemble_from_project(&mut project));
    assert!(!clear_ensemble_from_project(&mut project));
    Ok(())
}

#[test]
fn load_ensemble_rejects_corrupted_project_extension_payload() -> Result<(), String> {
    let mut project = build_test_project()?;
    project.extra_fields.insert(
        ORCHESTRAL_CONDUCTOR_EXTENSION_KEY.to_owned(),
        serde_json::json!({ "broken": true }),
    );
    assert!(matches!(
        load_ensemble_from_project(&project),
        Err(OrchestralEnsembleError::DeserializationFailed(_))
    ));
    Ok(())
}

#[test]
fn validation_rejects_invalid_section_definitions() -> Result<(), String> {
    let mut state =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    let duplicate = state.sections[0].clone();
    state.sections.push(duplicate);
    assert!(matches!(
        state.validate(),
        Err(OrchestralEnsembleError::DuplicateSectionId { .. })
    ));

    let mut bad_players =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    bad_players.sections[0].players = 0;
    assert!(matches!(
        bad_players.validate(),
        Err(OrchestralEnsembleError::InvalidPlayerCount { .. })
    ));

    let mut bad_desks =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    bad_desks.sections[0].desks = bad_desks.sections[0].players + 1;
    assert!(matches!(
        bad_desks.validate(),
        Err(OrchestralEnsembleError::InvalidDeskCount { .. })
    ));

    let mut bad_family =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    bad_family.sections[0].family = InstrumentFamily::Brass;
    assert!(matches!(
        bad_family.validate(),
        Err(OrchestralEnsembleError::FamilyMismatch { .. })
    ));
    Ok(())
}

#[test]
fn validation_rejects_out_of_bounds_stage_coordinates() -> Result<(), String> {
    let mut state =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    state.sections[0].stage_x_meters = 15.0;
    assert!(matches!(
        state.validate(),
        Err(OrchestralEnsembleError::StageCoordinateOutOfBounds { .. })
    ));

    let mut project = build_test_project()?;
    assert!(matches!(
        save_ensemble_to_project(&mut project, &state),
        Err(OrchestralEnsembleError::StageCoordinateOutOfBounds { .. })
    ));
    Ok(())
}

#[test]
fn guard_section_pitch_evaluates_section_sounding_pitch() -> Result<(), String> {
    let state = OrchestralEnsembleState::from_preset("classical_double_winds")
        .map_err(|err| err.to_string())?;
    let safe = state
        .guard_section_pitch("sec_violin_1", 72)
        .map_err(|err| err.to_string())?;
    assert_eq!(safe, PitchZoneStatus::Safe);

    let low = state
        .guard_section_pitch("sec_violin_1", 40)
        .map_err(|err| err.to_string())?;
    assert_eq!(low, PitchZoneStatus::OutOfRangeLow);

    assert!(matches!(
        state.guard_section_pitch("non_existent", 60),
        Err(OrchestralEnsembleError::SectionNotFound { .. })
    ));
    Ok(())
}

#[test]
fn history_executes_and_undoes_redoes_layout_and_position_changes() -> Result<(), String> {
    let mut state = OrchestralEnsembleState::from_preset("classical_double_winds")
        .map_err(|err| err.to_string())?;
    let initial = state.clone();
    let mut history = OrchestralEnsembleHistory::new(16);

    history
        .execute(
            &mut state,
            OrchestralEnsembleCommand::SwitchSeatingLayout {
                layout_style: SeatingLayoutStyle::German,
            },
        )
        .map_err(|err| err.to_string())?;
    let after_layout = state.clone();
    assert_eq!(state.layout_style, SeatingLayoutStyle::German);

    history
        .execute(
            &mut state,
            OrchestralEnsembleCommand::MoveSection {
                section_id: "sec_violin_1".to_owned(),
                stage_x_meters: -12.5,
                stage_y_meters: 3.5,
            },
        )
        .map_err(|err| err.to_string())?;
    let after_move = state.clone();
    let moved_v1 = state.section("sec_violin_1").ok_or("缺少第一小提琴声部")?;
    assert!((moved_v1.stage_x_meters - STAGE_X_MIN_METERS).abs() < 1e-6);
    assert!((moved_v1.stage_y_meters - 3.5).abs() < 1e-6);

    history.undo(&mut state).map_err(|err| err.to_string())?;
    assert_eq!(state, after_layout);
    history.undo(&mut state).map_err(|err| err.to_string())?;
    assert_eq!(state, initial);
    assert!(!history.can_undo());
    assert!(matches!(
        history.undo(&mut state),
        Err(OrchestralEnsembleError::NothingToUndo)
    ));

    history.redo(&mut state).map_err(|err| err.to_string())?;
    assert_eq!(state, after_layout);
    history.redo(&mut state).map_err(|err| err.to_string())?;
    assert_eq!(state, after_move);
    assert!(!history.can_redo());
    assert!(matches!(
        history.redo(&mut state),
        Err(OrchestralEnsembleError::NothingToRedo)
    ));
    Ok(())
}

#[test]
fn commands_add_remove_bind_and_update_players_atomically() -> Result<(), String> {
    let mut state = OrchestralEnsembleState::from_preset("woodwind_quintet_chamber")
        .map_err(|err| err.to_string())?;
    let original_count = state.sections.len();

    let new_slot = SectionSlot {
        section_id: "sec_celesta_solo".to_owned(),
        instrument_id: "celesta".to_owned(),
        label_zh: "钢片琴独奏".to_owned(),
        family: InstrumentFamily::Percussion,
        players: 1,
        desks: 1,
        stage_x_meters: -6.0,
        stage_y_meters: 11.0,
        bound_track_id: None,
    };
    apply_ensemble_command(
        &mut state,
        OrchestralEnsembleCommand::AddSection { slot: new_slot },
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(state.sections.len(), original_count + 1);

    let track_id = TrackId::new(7);
    apply_ensemble_command(
        &mut state,
        OrchestralEnsembleCommand::BindSectionTrack {
            section_id: "sec_celesta_solo".to_owned(),
            track_id: Some(track_id),
        },
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(
        state
            .section("sec_celesta_solo")
            .ok_or("缺少钢片琴声部")?
            .bound_track_id,
        Some(track_id)
    );

    apply_ensemble_command(
        &mut state,
        OrchestralEnsembleCommand::SetSectionPlayers {
            section_id: "sec_violin_1".to_owned(),
            players: 8,
            desks: 4,
        },
    )
    .map_err(|err| err.to_string())?;
    let v1 = state.section("sec_violin_1").ok_or("缺少第一小提琴声部")?;
    assert_eq!(v1.players, 8);
    assert_eq!(v1.desks, 4);

    apply_ensemble_command(
        &mut state,
        OrchestralEnsembleCommand::RemoveSection {
            section_id: "sec_celesta_solo".to_owned(),
        },
    )
    .map_err(|err| err.to_string())?;
    assert_eq!(state.sections.len(), original_count);
    Ok(())
}

#[test]
fn failed_command_leaves_ensemble_state_unmodified() -> Result<(), String> {
    let mut state = OrchestralEnsembleState::from_preset("modern_epic_brass_percussion")
        .map_err(|err| err.to_string())?;
    let snapshot = state.clone();

    assert!(matches!(
        apply_ensemble_command(
            &mut state,
            OrchestralEnsembleCommand::SetSectionPlayers {
                section_id: "sec_french_horn_f".to_owned(),
                players: 4,
                desks: 6,
            },
        ),
        Err(OrchestralEnsembleError::InvalidDeskCount { .. })
    ));
    assert_eq!(state, snapshot);

    assert!(matches!(
        apply_ensemble_command(
            &mut state,
            OrchestralEnsembleCommand::ApplyPreset {
                preset_id: "unknown_preset".to_owned(),
            },
        ),
        Err(OrchestralEnsembleError::UnknownPreset { .. })
    ));
    assert_eq!(state, snapshot);
    Ok(())
}

#[test]
fn players_by_family_aggregates_deterministically() -> Result<(), String> {
    let preset = find_orchestral_preset("chamber_strings").ok_or("缺少室内乐弦乐团模板")?;
    let by_family = preset.players_by_family();
    assert_eq!(by_family.get(&InstrumentFamily::Strings).copied(), Some(21));
    assert_eq!(
        by_family.get(&InstrumentFamily::Woodwinds).copied(),
        Some(2)
    );
    assert_eq!(by_family.get(&InstrumentFamily::Brass).copied(), None);
    assert_eq!(preset.total_players(), 23);

    let state =
        OrchestralEnsembleState::from_preset("chamber_strings").map_err(|err| err.to_string())?;
    assert_eq!(state.players_by_family(), by_family);
    assert_eq!(state.total_players(), 23);
    Ok(())
}

#[test]
fn chinese_display_names_are_non_empty_for_all_enums() {
    for family in [
        InstrumentFamily::Strings,
        InstrumentFamily::Woodwinds,
        InstrumentFamily::Brass,
        InstrumentFamily::Percussion,
    ] {
        assert!(!family.display_name_zh().is_empty());
    }
    for style in [SeatingLayoutStyle::American, SeatingLayoutStyle::German] {
        assert!(!style.display_name_zh().is_empty());
    }
    for status in [
        PitchZoneStatus::OutOfRangeLow,
        PitchZoneStatus::ExtremeLowWarning,
        PitchZoneStatus::Safe,
        PitchZoneStatus::ExtremeHighWarning,
        PitchZoneStatus::OutOfRangeHigh,
    ] {
        assert!(!status.display_name_zh().is_empty());
    }
}
