use unbound_daw_core::{
    NonEmptyString, guitar_fingering_tab, guitar_fretboard_model, model, timebase,
};

#[path = "../../src/guitar_rig_bridge.rs"]
mod guitar_rig_bridge;

use guitar_fingering_tab::{
    FingeringStylePreset, MidiFingeringInputEvent, NoteDuration, StrumDirection,
};
use guitar_fretboard_model::{
    BendPoint, FretPosition, GUITAR_TAB_STUDIO_EXTRA_KEY, GuitarChordVoicing, GuitarTechnique,
    GuitarTuningPreset, HarmonicKind, InstrumentStringKind, MAX_BEND_SEMITONES, MAX_CAPO_FRET,
    MAX_GUITAR_FRETS, MAX_VIBRATO_DEPTH_CENTS, MAX_VIBRATO_RATE_HZ, MIN_BEND_SEMITONES,
    MIN_VIBRATO_RATE_HZ, ScaleType, SlideKind, StringTuningProfile,
};
use guitar_rig_bridge::{
    BridgePickDirection, GuitarArticulationDspSnapshot, GuitarRigBridge, GuitarRigBridgeError,
    MAX_BRIDGE_STRINGS, midi_to_hz, model_kind_to_tab, model_pos_to_tab, model_preset_to_tab,
    model_technique_to_tab, model_tuning_to_tab, tab_kind_to_model, tab_pos_to_model,
    tab_preset_to_model, tab_technique_to_model, tab_tuning_to_model,
};
use model::Project;

fn make_test_project(name: &str) -> Result<Project, String> {
    let project_name = NonEmptyString::new(name).map_err(|e| e.to_string())?;
    let bpm = timebase::BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let sig =
        timebase::TimeSignature::new(4, timebase::BeatUnit::Quarter).map_err(|e| e.to_string())?;
    Ok(Project::new(
        project_name,
        timebase::Timebase::new(bpm, sig),
    ))
}

fn make_six_string_voicing(id: &str, symbol: &str) -> GuitarChordVoicing {
    GuitarChordVoicing {
        id: id.to_string(),
        symbol: symbol.to_string(),
        root_pitch_class: 0,
        base_fret: 1,
        frets: vec![None, Some(3), Some(2), Some(0), Some(1), Some(0)],
        fingers: vec![0, 3, 2, 0, 1, 0],
        barre_fret: None,
    }
}

#[test]
fn pick_direction_names_and_strum_mapping() {
    let pairs = [
        (BridgePickDirection::Down, StrumDirection::Down),
        (BridgePickDirection::Up, StrumDirection::Up),
        (BridgePickDirection::Alternate, StrumDirection::BrushDown),
        (
            BridgePickDirection::Fingerstyle,
            StrumDirection::ArpeggioDown,
        ),
    ];
    for (dir, expected_strum) in pairs {
        assert!(!dir.display_name_zh().is_empty());
        assert_eq!(dir.to_tab_strum(), expected_strum);
    }
}

#[test]
fn midi_to_hz_reference_and_upper_clamp() {
    assert!((midi_to_hz(57) - 220.0).abs() < 1e-3);
    assert!((midi_to_hz(69) - 440.0).abs() < 1e-3);
    assert!((midi_to_hz(81) - 880.0).abs() < 1e-3);
    assert!((midi_to_hz(127) - midi_to_hz(200)).abs() < 1e-6);
    assert!(midi_to_hz(0) > 8.0);
    assert!(midi_to_hz(255).is_finite());
}

#[test]
fn articulation_dsp_snapshot_boundary_and_invalid_values() -> Result<(), String> {
    let mut bridge = GuitarRigBridge::from_preset(GuitarTuningPreset::StandardSix);
    let initial = GuitarArticulationDspSnapshot::default();
    initial.validate().map_err(|e| e.to_string())?;
    assert_eq!(bridge.articulation_dsp(), initial);

    let min_snap = GuitarArticulationDspSnapshot {
        sympathetic_resonance_mix: 0.0,
        sympathetic_decay_seconds: 0.05,
        palm_mute_depth: 0.0,
        bend_semitones: MIN_BEND_SEMITONES,
        vibrato_depth_cents: 0.0,
        vibrato_rate_hz: MIN_VIBRATO_RATE_HZ,
        slide_glide_ms: 0.0,
    };
    bridge
        .set_articulation_dsp(min_snap)
        .map_err(|e| e.to_string())?;
    assert_eq!(bridge.articulation_dsp(), min_snap);

    let max_snap = GuitarArticulationDspSnapshot {
        sympathetic_resonance_mix: 1.0,
        sympathetic_decay_seconds: 10.0,
        palm_mute_depth: 1.0,
        bend_semitones: MAX_BEND_SEMITONES,
        vibrato_depth_cents: MAX_VIBRATO_DEPTH_CENTS,
        vibrato_rate_hz: MAX_VIBRATO_RATE_HZ,
        slide_glide_ms: 1000.0,
    };
    bridge
        .set_articulation_dsp(max_snap)
        .map_err(|e| e.to_string())?;
    assert_eq!(bridge.articulation_dsp(), max_snap);

    let invalid_cases = [
        GuitarArticulationDspSnapshot {
            sympathetic_resonance_mix: -0.01,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            sympathetic_resonance_mix: 1.01,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            sympathetic_resonance_mix: f32::NAN,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            sympathetic_decay_seconds: 0.04,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            sympathetic_decay_seconds: 10.1,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            sympathetic_decay_seconds: f32::INFINITY,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            palm_mute_depth: -0.1,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            palm_mute_depth: 1.5,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            palm_mute_depth: f32::NEG_INFINITY,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            bend_semitones: MIN_BEND_SEMITONES - 0.1,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            bend_semitones: MAX_BEND_SEMITONES + 0.1,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            bend_semitones: f32::NAN,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            vibrato_depth_cents: -1.0,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            vibrato_depth_cents: MAX_VIBRATO_DEPTH_CENTS + 1.0,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            vibrato_rate_hz: MIN_VIBRATO_RATE_HZ - 0.05,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            vibrato_rate_hz: MAX_VIBRATO_RATE_HZ + 0.5,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            slide_glide_ms: -0.5,
            ..max_snap
        },
        GuitarArticulationDspSnapshot {
            slide_glide_ms: 1000.5,
            ..max_snap
        },
    ];

    for bad in invalid_cases {
        let res = bridge.set_articulation_dsp(bad);
        assert!(matches!(
            res,
            Err(GuitarRigBridgeError::InvalidParameter { .. })
        ));
        assert_eq!(bridge.articulation_dsp(), max_snap);
    }
    Ok(())
}

#[test]
fn instrument_kind_preset_and_pos_roundtrip() -> Result<(), String> {
    let kinds = [
        InstrumentStringKind::GuitarSix,
        InstrumentStringKind::GuitarSeven,
        InstrumentStringKind::GuitarEight,
        InstrumentStringKind::BassFour,
        InstrumentStringKind::BassFive,
        InstrumentStringKind::BassSix,
    ];
    for kind in kinds {
        assert_eq!(tab_kind_to_model(model_kind_to_tab(kind)), kind);
    }

    for preset in GuitarTuningPreset::ALL {
        assert_eq!(tab_preset_to_model(model_preset_to_tab(preset)), preset);
        let bridge = GuitarRigBridge::from_preset(preset);
        let tab_tuning = bridge.tab_tuning().map_err(|e| e.to_string())?;
        let back = tab_tuning_to_model(&tab_tuning).map_err(|e| e.to_string())?;
        assert_eq!(back, *bridge.tuning());
    }

    for pos in [
        FretPosition {
            string_index: 0,
            fret: 0,
        },
        FretPosition {
            string_index: 7,
            fret: MAX_GUITAR_FRETS,
        },
    ] {
        assert_eq!(tab_pos_to_model(model_pos_to_tab(pos)), pos);
    }
    Ok(())
}

#[test]
fn tuning_conversion_rejects_invalid_profiles() {
    let base = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);

    let mut empty_name = base.clone();
    empty_name.name_zh = "   ".to_string();
    assert!(matches!(
        GuitarRigBridge::new(empty_name.clone()),
        Err(GuitarRigBridgeError::Model(_))
    ));
    assert!(matches!(
        model_tuning_to_tab(&empty_name),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut bad_count = base.clone();
    bad_count.open_midi_pitches = vec![40, 45, 50];
    assert!(matches!(
        GuitarRigBridge::new(bad_count),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut bad_fret_zero = base.clone();
    bad_fret_zero.fret_count = 0;
    assert!(matches!(
        model_tuning_to_tab(&bad_fret_zero),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut bad_fret_high = base.clone();
    bad_fret_high.fret_count = MAX_GUITAR_FRETS + 1;
    assert!(matches!(
        model_tuning_to_tab(&bad_fret_high),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut bad_pitch = base.clone();
    bad_pitch.open_midi_pitches[0] = 128;
    assert!(matches!(
        model_tuning_to_tab(&bad_pitch),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut bad_capo = base;
    bad_capo.capo_fret = MAX_CAPO_FRET + 1;
    assert!(matches!(
        GuitarRigBridge::new(bad_capo),
        Err(GuitarRigBridgeError::Model(_))
    ));

    let mut invalid_tab = match model_tuning_to_tab(&StringTuningProfile::from_preset(
        GuitarTuningPreset::StandardSix,
    )) {
        Ok(v) => v,
        Err(_) => return,
    };
    invalid_tab.capo_fret = MAX_CAPO_FRET + 2;
    assert!(matches!(
        tab_tuning_to_model(&invalid_tab),
        Err(GuitarRigBridgeError::Tab(_))
    ));
}

#[test]
fn technique_conversion_slides_harmonics_and_error_paths() -> Result<(), String> {
    let slide_kinds = [
        SlideKind::LegatoUp,
        SlideKind::LegatoDown,
        SlideKind::ShiftUp,
        SlideKind::ShiftDown,
        SlideKind::IntoFromBelow,
        SlideKind::OutDownward,
    ];
    for kind in slide_kinds {
        let tech = GuitarTechnique::Slide(kind);
        let tab_tech = model_technique_to_tab(&tech).map_err(|e| e.to_string())?;
        let back = tab_technique_to_model(&tab_tech).map_err(|e| e.to_string())?;
        assert_eq!(back, tech);
    }

    let harmonics = [
        (HarmonicKind::Natural, 12),
        (HarmonicKind::Artificial, 19),
        (HarmonicKind::Pinch, 7),
    ];
    for (kind, touch_fret) in harmonics {
        let tech = GuitarTechnique::Harmonic { kind, touch_fret };
        let tab_tech = model_technique_to_tab(&tech).map_err(|e| e.to_string())?;
        let back = tab_technique_to_model(&tab_tech).map_err(|e| e.to_string())?;
        assert_eq!(back, tech);
    }

    let invalid_techs = [
        GuitarTechnique::Bend {
            points: Vec::new(),
            pre_bend: false,
        },
        GuitarTechnique::Bend {
            points: vec![BendPoint {
                normalized_time: f32::NAN,
                semitone_offset: 1.0,
            }],
            pre_bend: false,
        },
        GuitarTechnique::Bend {
            points: vec![
                BendPoint {
                    normalized_time: 0.5,
                    semitone_offset: 0.0,
                },
                BendPoint {
                    normalized_time: 0.5,
                    semitone_offset: 1.0,
                },
            ],
            pre_bend: false,
        },
        GuitarTechnique::Bend {
            points: vec![BendPoint {
                normalized_time: 0.2,
                semitone_offset: MAX_BEND_SEMITONES + 1.0,
            }],
            pre_bend: true,
        },
        GuitarTechnique::Vibrato {
            depth_cents: -5.0,
            rate_hz: 5.0,
        },
        GuitarTechnique::Vibrato {
            depth_cents: 40.0,
            rate_hz: f32::INFINITY,
        },
        GuitarTechnique::PalmMute { depth: 1.2 },
        GuitarTechnique::PalmMute { depth: f32::NAN },
        GuitarTechnique::Harmonic {
            kind: HarmonicKind::Natural,
            touch_fret: 1,
        },
    ];

    for bad in invalid_techs {
        assert!(matches!(
            model_technique_to_tab(&bad),
            Err(GuitarRigBridgeError::Model(_))
        ));
    }
    Ok(())
}

#[test]
fn capo_and_open_string_freqs_boundaries() -> Result<(), String> {
    let mut bridge = GuitarRigBridge::from_preset(GuitarTuningPreset::StandardSix);
    bridge.set_capo(0).map_err(|e| e.to_string())?;
    let base_freqs = bridge.open_string_freqs_hz();
    assert!(base_freqs[0] > 82.0 && base_freqs[0] < 83.0);
    assert_eq!(base_freqs[6], 0.0);
    assert_eq!(base_freqs[7], 0.0);

    bridge.set_capo(MAX_CAPO_FRET).map_err(|e| e.to_string())?;
    let octave_freqs = bridge.open_string_freqs_hz();
    assert!((octave_freqs[0] - base_freqs[0] * 2.0).abs() < 1e-2);

    assert!(matches!(
        bridge.set_capo(MAX_CAPO_FRET + 1),
        Err(GuitarRigBridgeError::Model(_))
    ));
    assert!(matches!(
        bridge.set_capo(u8::MAX),
        Err(GuitarRigBridgeError::Model(_))
    ));
    assert_eq!(bridge.tuning().capo_fret, MAX_CAPO_FRET);

    let bass = GuitarRigBridge::from_preset(GuitarTuningPreset::BassFourStandard);
    let bass_freqs = bass.open_string_freqs_hz();
    for idx in 0..4 {
        assert!(bass_freqs[idx] > 0.0);
    }
    for idx in 4..MAX_BRIDGE_STRINGS {
        assert_eq!(bass_freqs[idx], 0.0);
    }

    let eight = GuitarRigBridge::from_preset(GuitarTuningPreset::EightStringStandard);
    let eight_freqs = eight.open_string_freqs_hz();
    for freq in eight_freqs {
        assert!(freq > 0.0);
    }
    Ok(())
}

#[test]
fn voicing_to_strum_snapshot_errors_and_bounds() -> Result<(), String> {
    let six = GuitarRigBridge::from_preset(GuitarTuningPreset::StandardSix);
    let seven = GuitarRigBridge::from_preset(GuitarTuningPreset::SevenStringStandard);
    let voicing = make_six_string_voicing("custom-c", "C");

    let mismatch =
        seven.voicing_to_strum_snapshot(&voicing, BridgePickDirection::Down, 0.8, 20.0, 0.5);
    assert!(matches!(
        mismatch,
        Err(GuitarRigBridgeError::VoicingStringCountMismatch {
            voicing_strings: 6,
            tuning_strings: 7,
            ..
        })
    ));

    let missing_symbol =
        six.symbol_to_strum_snapshot("NO_SUCH_CHORD_XYZ", BridgePickDirection::Up, 0.7);
    assert!(matches!(
        missing_symbol,
        Err(GuitarRigBridgeError::ChordNotFound { .. })
    ));

    let bad_params = [
        (-0.01, 20.0, 0.5),
        (1.01, 20.0, 0.5),
        (f32::NAN, 20.0, 0.5),
        (0.5, -1.0, 0.5),
        (0.5, 250.1, 0.5),
        (0.5, f32::INFINITY, 0.5),
        (0.5, 20.0, -0.1),
        (0.5, 20.0, 1.1),
        (0.5, 20.0, f32::NEG_INFINITY),
    ];
    for (velocity, spread, brightness) in bad_params {
        let res = six.voicing_to_strum_snapshot(
            &voicing,
            BridgePickDirection::Alternate,
            velocity,
            spread,
            brightness,
        );
        assert!(matches!(
            res,
            Err(GuitarRigBridgeError::InvalidParameter { .. })
        ));
    }

    let min_snap = six
        .voicing_to_strum_snapshot(&voicing, BridgePickDirection::Down, 0.0, 0.0, 0.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(min_snap.string_count, 6);
    assert_eq!(min_snap.frets[0], None);
    assert_eq!(min_snap.frets[1], Some(3));
    assert_eq!(min_snap.frets[6], None);
    assert_eq!(min_snap.frets[7], None);

    let max_snap = six
        .voicing_to_strum_snapshot(&voicing, BridgePickDirection::Fingerstyle, 1.0, 250.0, 1.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(max_snap.spread_ms, 250.0);

    let mut invalid_voicing = voicing;
    invalid_voicing.root_pitch_class = 12;
    assert!(matches!(
        six.voicing_to_strum_snapshot(&invalid_voicing, BridgePickDirection::Down, 0.5, 10.0, 0.5),
        Err(GuitarRigBridgeError::Model(_))
    ));
    Ok(())
}

#[test]
fn tab_document_and_parse_ascii_guards() -> Result<(), String> {
    let mut bridge = GuitarRigBridge::from_preset(GuitarTuningPreset::StandardSix);
    bridge.set_default_style(FingeringStylePreset::OpenPosition);
    assert_eq!(bridge.default_style(), FingeringStylePreset::OpenPosition);

    let sample_events = vec![MidiFingeringInputEvent {
        event_id: 1,
        start_tick: 0,
        duration_ticks: 480,
        pitches: vec![40, 47, 52],
        prefer_legato_from_prev: false,
    }];

    assert!(matches!(
        bridge.build_tab_document_from_midi("   ", 120, &sample_events, NoteDuration::Quarter),
        Err(GuitarRigBridgeError::EmptyDocumentTitle)
    ));
    assert!(matches!(
        bridge.build_tab_document_from_midi("低速边界", 19, &sample_events, NoteDuration::Quarter),
        Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: 19 })
    ));
    assert!(matches!(
        bridge.build_tab_document_from_midi("高速边界", 401, &sample_events, NoteDuration::Quarter),
        Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: 401 })
    ));

    let min_bpm_doc = bridge
        .build_tab_document_from_midi("  极慢速  ", 20, &sample_events, NoteDuration::Quarter)
        .map_err(|e| e.to_string())?;
    assert_eq!(min_bpm_doc.title, "极慢速");
    assert_eq!(min_bpm_doc.tempo_bpm, 20);

    let max_bpm_doc = bridge
        .build_tab_document_from_midi("极快速", 400, &[], NoteDuration::Eighth)
        .map_err(|e| e.to_string())?;
    assert_eq!(max_bpm_doc.tempo_bpm, 400);
    assert!(max_bpm_doc.measures.is_empty());

    assert!(matches!(
        bridge.parse_ascii("", "  ", 120),
        Err(GuitarRigBridgeError::EmptyDocumentTitle)
    ));
    assert!(matches!(
        bridge.parse_ascii("", "标题", 19),
        Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: 19 })
    ));
    assert!(matches!(
        bridge.parse_ascii("", "标题", 401),
        Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: 401 })
    ));

    assert!(matches!(
        bridge.decode_gp("NOT_A_VALID_GP_PAYLOAD"),
        Err(GuitarRigBridgeError::Tab(_))
    ));

    let matrix = bridge
        .build_fretboard_matrix(0, ScaleType::Major.pitch_class_mask(0))
        .map_err(|e| e.to_string())?;
    assert!(!matrix.cells.is_empty());
    assert!(!bridge.compatible_voicings().is_empty());
    Ok(())
}

#[test]
fn project_persistence_edge_cases_and_isolation() -> Result<(), String> {
    let mut project = make_test_project("边界持久化工程")?;
    let drop_d = GuitarRigBridge::from_preset(GuitarTuningPreset::DropD);

    assert!(matches!(
        drop_d.save_track_tuning(&mut project, ""),
        Err(GuitarRigBridgeError::EmptyTrackKey)
    ));
    assert!(matches!(
        drop_d.save_track_tuning(&mut project, "   "),
        Err(GuitarRigBridgeError::EmptyTrackKey)
    ));

    let mut reader = GuitarRigBridge::from_preset(GuitarTuningPreset::StandardSix);
    assert!(matches!(
        reader.load_track_tuning(&project, " "),
        Err(GuitarRigBridgeError::EmptyTrackKey)
    ));
    let missing = reader
        .load_track_tuning(&project, "non_existent")
        .map_err(|e| e.to_string())?;
    assert!(missing.is_none());
    assert_eq!(
        reader.tuning().open_midi_pitches,
        GuitarTuningPreset::StandardSix.open_midi_pitches()
    );

    let hash_first = drop_d
        .save_track_tuning(&mut project, "  lead  ")
        .map_err(|e| e.to_string())?;
    let hash_second = drop_d
        .save_track_tuning(&mut project, "lead")
        .map_err(|e| e.to_string())?;
    assert_eq!(hash_first, hash_second);

    let loaded = reader
        .load_track_tuning(&project, "lead")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        loaded.as_ref().map(|p| &p.open_midi_pitches),
        Some(&drop_d.tuning().open_midi_pitches)
    );

    let custom = make_six_string_voicing("custom-c-add9", "Cadd9");
    let custom_hash_a = drop_d
        .save_custom_voicing(&mut project, custom.clone())
        .map_err(|e| e.to_string())?;
    let custom_hash_b = drop_d
        .save_custom_voicing(&mut project, custom)
        .map_err(|e| e.to_string())?;
    assert_eq!(custom_hash_a, custom_hash_b);

    let mut bad_voicing = make_six_string_voicing("   ", "Bad");
    assert!(matches!(
        drop_d.save_custom_voicing(&mut project, bad_voicing.clone()),
        Err(GuitarRigBridgeError::Model(_))
    ));
    bad_voicing.id = "bad-symbol".to_string();
    bad_voicing.symbol = "  ".to_string();
    assert!(matches!(
        drop_d.save_custom_voicing(&mut project, bad_voicing),
        Err(GuitarRigBridgeError::Model(_))
    ));

    project.extra_fields.insert(
        GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
        serde_json::json!({ "invalid": 123 }),
    );
    assert!(matches!(
        drop_d.load_project_state(&project),
        Err(GuitarRigBridgeError::Model(_))
    ));
    assert!(matches!(
        drop_d.save_track_tuning(&mut project, "lead"),
        Err(GuitarRigBridgeError::Model(_))
    ));
    assert!(matches!(
        reader.load_track_tuning(&project, "lead"),
        Err(GuitarRigBridgeError::Model(_))
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let src = include_str!("guitar_rig_bridge_suite.rs");
    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ext", "ern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pan", "ic!");
    let todo_macro = concat!("to", "do!");
    let unimpl_macro = concat!("unimple", "mented!");

    assert!(!src.contains(slash_slash));
    assert!(!src.contains(slash_star));
    assert!(!src.contains(star_slash));
    assert!(!src.contains(unsafe_kw));
    assert!(!src.contains(extern_kw));
    assert!(!src.contains(hash_map));
    assert!(!src.contains(hash_set));
    assert!(!src.contains(unwrap_call));
    assert!(!src.contains(expect_call));
    assert!(!src.contains(panic_macro));
    assert!(!src.contains(todo_macro));
    assert!(!src.contains(unimpl_macro));
}
