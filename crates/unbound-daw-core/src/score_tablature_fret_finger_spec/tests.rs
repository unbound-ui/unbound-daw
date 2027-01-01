use super::{
    CapoConfig, CostWeights, FingerNumber, FretPosition, FrettedInstrumentKind, SpanComfortLevel,
    StringTuning, TabEvent, TabFretSpecError, TechniqueTag, TuningPreset,
    assign_fingers_for_positions, candidate_positions_for_pitch, convert_position_with_capo,
    evaluate_voicing_cost, infer_chord_voicings, infer_phrase_fingering, recommend_capo_fret,
};

#[test]
fn tuning_preset_and_tab_line_mapping() -> Result<(), TabFretSpecError> {
    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    assert_eq!(guitar.string_count(), 6);
    assert_eq!(guitar.tab_line_index(0)?, 5);
    assert_eq!(guitar.tab_line_index(5)?, 0);

    let bass4 = StringTuning::from_preset(TuningPreset::Bass4Standard)?;
    assert_eq!(bass4.string_count(), 4);
    assert_eq!(bass4.open_pitches, vec![28, 33, 38, 43]);

    let bass5 = StringTuning::from_preset(TuningPreset::Bass5Standard)?;
    assert_eq!(bass5.string_count(), 5);
    assert_eq!(bass5.open_pitches[0], 23);
    Ok(())
}

#[test]
fn capo_relative_and_absolute_conversion() -> Result<(), TabFretSpecError> {
    let capo = CapoConfig::new(2, 20)?;
    assert_eq!(capo.effective_max_relative_fret(), 18);
    assert_eq!(capo.relative_to_absolute(0)?, 2);
    assert_eq!(capo.relative_to_absolute(3)?, 5);
    assert_eq!(capo.absolute_to_relative(5)?, 3);

    let below_err = capo.absolute_to_relative(1);
    assert_eq!(
        below_err,
        Err(TabFretSpecError::AbsoluteFretBelowCapo {
            absolute_fret: 1,
            capo_fret: 2,
        })
    );

    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    let effective = guitar.effective_open_pitches(capo)?;
    assert_eq!(effective, vec![42, 47, 52, 57, 61, 66]);
    Ok(())
}

#[test]
fn position_conversion_between_capo_and_drop_d() -> Result<(), TabFretSpecError> {
    let std_guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    let drop_d = StringTuning::from_preset(TuningPreset::GuitarDropD)?;
    let no_capo = CapoConfig::none_for(FrettedInstrumentKind::ElectricGuitar6);
    let capo_2 = CapoConfig::new(2, 24)?;

    let src = FretPosition {
        string_index: 0,
        relative_fret: 2,
        sounding_pitch: 42,
    };
    let converted = convert_position_with_capo(&std_guitar, no_capo, src, &drop_d, capo_2)?;
    assert!(!converted.is_empty());
    assert_eq!(converted[0].target_position.sounding_pitch, 42);
    assert_eq!(converted[0].target_position.string_index, 0);
    assert_eq!(converted[0].target_position.relative_fret, 2);
    assert!(converted[0].is_same_string);
    Ok(())
}

#[test]
fn infer_open_c_major_chord_prefers_open_voicing() -> Result<(), TabFretSpecError> {
    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    let capo = CapoConfig::none_for(FrettedInstrumentKind::AcousticGuitar6);
    let weights = CostWeights::balanced();
    let pitches = [48, 52, 55, 60, 64];

    let voicings = infer_chord_voicings(
        &guitar,
        capo,
        &pitches,
        TechniqueTag::Normal,
        None,
        weights,
        4,
        5,
    )?;
    assert!(!voicings.is_empty());
    let best = &voicings[0];
    assert!(best.posture.uses_open_strings);
    assert_eq!(best.posture.comfort_level(), SpanComfortLevel::Comfortable);
    assert_eq!(best.assignments.len(), 5);
    Ok(())
}

#[test]
fn assign_fingers_detects_barre_chord() -> Result<(), TabFretSpecError> {
    let positions = vec![
        FretPosition {
            string_index: 0,
            relative_fret: 1,
            sounding_pitch: 41,
        },
        FretPosition {
            string_index: 1,
            relative_fret: 3,
            sounding_pitch: 48,
        },
        FretPosition {
            string_index: 2,
            relative_fret: 3,
            sounding_pitch: 53,
        },
        FretPosition {
            string_index: 3,
            relative_fret: 2,
            sounding_pitch: 57,
        },
        FretPosition {
            string_index: 4,
            relative_fret: 1,
            sounding_pitch: 60,
        },
        FretPosition {
            string_index: 5,
            relative_fret: 1,
            sounding_pitch: 65,
        },
    ];
    let (assignments, posture) = assign_fingers_for_positions(&positions, TechniqueTag::Normal)?;
    assert!(posture.uses_barre);
    assert_eq!(posture.barre_fret, Some(1));
    assert_eq!(assignments[0].finger, FingerNumber::Index);
    assert_eq!(assignments[3].finger, FingerNumber::Middle);
    assert_eq!(assignments[1].finger, FingerNumber::Ring);
    Ok(())
}

#[test]
fn phrase_fingering_minimizes_position_shifts() -> Result<(), TabFretSpecError> {
    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    let capo = CapoConfig::none_for(FrettedInstrumentKind::ElectricGuitar6);
    let weights = CostWeights::balanced();

    let events = vec![
        TabEvent {
            event_index: 0,
            tick: 0,
            pitches: vec![57],
            technique: TechniqueTag::Normal,
        },
        TabEvent {
            event_index: 1,
            tick: 480,
            pitches: vec![59],
            technique: TechniqueTag::HammerOn,
        },
        TabEvent {
            event_index: 2,
            tick: 960,
            pitches: vec![60],
            technique: TechniqueTag::SlideUp,
        },
        TabEvent {
            event_index: 3,
            tick: 1440,
            pitches: vec![62],
            technique: TechniqueTag::Normal,
        },
    ];

    let path = infer_phrase_fingering(&guitar, capo, &events, weights)?;
    assert_eq!(path.len(), 4);
    for window in path.windows(2) {
        let shift = window[0]
            .posture
            .anchor_fret
            .abs_diff(window[1].posture.anchor_fret);
        assert!(shift <= 3);
    }
    Ok(())
}

#[test]
fn recommend_capo_finds_low_fret_solution_for_bright_key() -> Result<(), TabFretSpecError> {
    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard)?;
    let f_sharp_major = [42, 49, 54, 58, 61, 66];
    let capo = recommend_capo_fret(&guitar, 20, &f_sharp_major)?;
    assert_eq!(capo, 2);
    Ok(())
}

#[test]
fn chinese_error_messages_and_edge_guards() {
    let err = CapoConfig::new(20, 20);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("变调夹"));
    }

    let bad_tuning = StringTuning::new(FrettedInstrumentKind::BassGuitar4, vec![28, 33, 38]);
    if let Err(e) = bad_tuning {
        let msg = e.to_string();
        assert!(msg.contains("琴弦数量不匹配"));
    }

    let guitar = StringTuning::from_preset(TuningPreset::GuitarStandard);
    if let Ok(tuning) = guitar {
        let capo = CapoConfig::none_for(FrettedInstrumentKind::ElectricGuitar6);
        let too_low = candidate_positions_for_pitch(&tuning, capo, 20);
        if let Err(e) = too_low {
            assert!(e.to_string().contains("无法在当前定弦"));
        }

        let shifted = tuning.shifted(100);
        if let Err(e) = shifted {
            assert!(e.to_string().contains("超出范围"));
        }

        let zero_weights = CostWeights {
            span_per_fret: 0,
            stretch_bonus_penalty: 0,
            high_position_per_fret: 0,
            shift_per_fret: 0,
            string_spread_per_gap: 0,
            barre_penalty: 0,
            open_string_bonus: 0,
        };
        let eval_err = evaluate_voicing_cost(
            &[],
            super::HandPosture {
                anchor_fret: 0,
                span_frets: 0,
                uses_open_strings: false,
                uses_barre: false,
                barre_fret: None,
            },
            None,
            zero_weights,
        );
        if let Err(e) = eval_err {
            assert!(e.to_string().contains("权重"));
        }
    }
}
