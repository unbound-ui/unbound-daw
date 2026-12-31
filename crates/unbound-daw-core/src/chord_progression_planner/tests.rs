use super::{
    ChordInversion, ChordPlannerError, ChordQuality, ChordStepInput, HarmonicFunction, MusicalKey,
    PitchClass, ScaleMode, evaluate_transition, optimize_next_voicing, plan_progression,
    recognize_chord,
};

fn err_str(err: ChordPlannerError) -> String {
    err.to_string()
}

#[test]
fn c_major_and_minor_scale_tables_match_theory() -> Result<(), String> {
    let c_major = MusicalKey::new(PitchClass::new(0), ScaleMode::Major);
    let table = c_major.scale_table();
    assert_eq!(table.len(), 7);
    let target_triads = ["C", "Dm", "Em", "F", "G", "Am", "Bdim"];
    let target_sevenths = ["Cmaj7", "Dm7", "Em7", "Fmaj7", "G7", "Am7", "Bm7b5"];
    let target_romans = ["I", "ii", "iii", "IV", "V", "vi", "vii°"];
    for idx in 0..7 {
        assert_eq!(table[idx].degree, (idx + 1) as u8);
        assert_eq!(table[idx].triad_symbol, target_triads[idx]);
        assert_eq!(table[idx].seventh_symbol, target_sevenths[idx]);
        assert_eq!(table[idx].roman_numeral, target_romans[idx]);
    }
    assert_eq!(table[0].function, HarmonicFunction::Tonic);
    assert_eq!(table[3].function, HarmonicFunction::Subdominant);
    assert_eq!(table[4].function, HarmonicFunction::Dominant);

    let a_harmonic = MusicalKey::new(PitchClass::new(9), ScaleMode::HarmonicMinor);
    let g_sharp = PitchClass::new(8);
    assert!(a_harmonic.contains_pitch_class(g_sharp));
    assert_eq!(a_harmonic.leading_tone(), Some(g_sharp));
    let v_chord = match a_harmonic.diatonic_triad(5) {
        Some(chord) => chord,
        None => return Err("和声小调五级和弦缺失".to_string()),
    };
    assert_eq!(v_chord.symbol(), "E");
    assert_eq!(v_chord.quality, ChordQuality::Major);

    let a_natural = MusicalKey::new(PitchClass::new(9), ScaleMode::NaturalMinor);
    assert_eq!(a_natural.leading_tone(), None);
    let nat_v = match a_natural.diatonic_triad(5) {
        Some(chord) => chord,
        None => return Err("自然小调五级和弦缺失".to_string()),
    };
    assert_eq!(nat_v.symbol(), "Em");
    assert_eq!(nat_v.quality, ChordQuality::Minor);

    let a_melodic = MusicalKey::new(PitchClass::new(9), ScaleMode::MelodicMinor);
    assert!(a_melodic.contains_pitch_class(PitchClass::new(6)));
    assert!(a_melodic.contains_pitch_class(PitchClass::new(8)));
    Ok(())
}

#[test]
fn recognizes_triads_sevenths_and_inversions() -> Result<(), String> {
    let c_maj = recognize_chord(&[60, 64, 67]).map_err(err_str)?;
    assert_eq!(c_maj.symbol(), "C");
    assert_eq!(c_maj.quality, ChordQuality::Major);
    assert_eq!(c_maj.inversion, ChordInversion::RootPosition);

    let c_first = recognize_chord(&[52, 60, 67, 72]).map_err(err_str)?;
    assert_eq!(c_first.symbol(), "C/E");
    assert_eq!(c_first.inversion, ChordInversion::FirstInversion);

    let c_second = recognize_chord(&[55, 60, 64]).map_err(err_str)?;
    assert_eq!(c_second.symbol(), "C/G");
    assert_eq!(c_second.inversion, ChordInversion::SecondInversion);

    let g7_third = recognize_chord(&[53, 55, 59, 62]).map_err(err_str)?;
    assert_eq!(g7_third.symbol(), "G7/F");
    assert_eq!(g7_third.quality, ChordQuality::Dominant7);
    assert_eq!(g7_third.inversion, ChordInversion::ThirdInversion);

    let d_half_dim = recognize_chord(&[62, 65, 68, 72]).map_err(err_str)?;
    assert_eq!(d_half_dim.symbol(), "Dm7b5");
    assert_eq!(d_half_dim.quality, ChordQuality::HalfDiminished7);

    let b_dim7 = recognize_chord(&[59, 62, 65, 68]).map_err(err_str)?;
    assert_eq!(b_dim7.symbol(), "Bdim7");
    assert_eq!(b_dim7.quality, ChordQuality::Diminished7);

    let c_min_maj7 = recognize_chord(&[60, 63, 67, 71]).map_err(err_str)?;
    assert_eq!(c_min_maj7.symbol(), "CmMaj7");

    let c_aug_maj7 = recognize_chord(&[60, 64, 68, 71]).map_err(err_str)?;
    assert_eq!(c_aug_maj7.symbol(), "CaugMaj7");
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let empty_err = recognize_chord(&[]);
    assert_eq!(empty_err, Err(ChordPlannerError::EmptyChordNotes));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let few_err = recognize_chord(&[60, 64]);
    assert!(matches!(
        few_err,
        Err(ChordPlannerError::TooFewChordNotes { count: 2 })
    ));

    let many_err = recognize_chord(&[60, 64, 67, 71, 74]);
    assert!(matches!(
        many_err,
        Err(ChordPlannerError::TooManyChordNotes { count: 5 })
    ));

    let midi_err = recognize_chord(&[60, 64, 128]);
    assert!(matches!(
        midi_err,
        Err(ChordPlannerError::InvalidMidiPitch { pitch: 128 })
    ));

    let cluster_err = recognize_chord(&[60, 61, 62]);
    assert!(matches!(
        cluster_err,
        Err(ChordPlannerError::UnrecognizedChord { .. })
    ));
    if let Err(err) = cluster_err {
        assert!(err.to_string().contains("无法识别"));
    }

    let key = MusicalKey::new(PitchClass::new(0), ScaleMode::Major);
    let bpm_err = plan_progression(
        key,
        0.0,
        &[ChordStepInput {
            midi_notes: vec![60, 64, 67],
            duration_beats: 4.0,
        }],
        false,
    );
    assert!(matches!(
        bpm_err,
        Err(ChordPlannerError::InvalidTempoBpm { .. })
    ));

    let strict_err = plan_progression(
        key,
        120.0,
        &[ChordStepInput {
            midi_notes: vec![62, 66, 69],
            duration_beats: 4.0,
        }],
        true,
    );
    assert!(matches!(
        strict_err,
        Err(ChordPlannerError::KeyMismatch { .. })
    ));
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("调外音"));
    }

    let range_res = recognize_chord(&[60, 64, 67])
        .and_then(|chord| optimize_next_voicing(&[60, 64, 67], &chord, 60, 65));
    assert!(matches!(
        range_res,
        Err(ChordPlannerError::VoiceLeadingRangeInvalid { .. })
    ));
}

#[test]
fn scores_voice_leading_parallel_motion_and_leading_tone() -> Result<(), String> {
    let key = MusicalKey::new(PitchClass::new(0), ScaleMode::Major);
    let g7 = recognize_chord(&[55, 59, 62, 65]).map_err(err_str)?;
    let c_maj = recognize_chord(&[60, 64, 67]).map_err(err_str)?;
    let smooth = evaluate_transition(0, &g7, &[55, 59, 62, 65], 1, &c_maj, &[60, 60, 64, 67], key);
    assert_eq!(smooth.leading_tone_resolved, Some(true));
    assert!(smooth.smoothness_score >= 70.0);

    let f_maj = recognize_chord(&[53, 57, 60]).map_err(err_str)?;
    let g_maj = recognize_chord(&[55, 59, 62]).map_err(err_str)?;
    let parallel = evaluate_transition(0, &f_maj, &[53, 60, 65], 1, &g_maj, &[55, 62, 67], key);
    assert!(parallel.parallel_fifths_count >= 1);
    assert!(parallel.parallel_octaves_count >= 1);
    assert!(parallel.issues.iter().any(|msg| msg.contains("平行五度")));
    assert!(parallel.issues.iter().any(|msg| msg.contains("平行八度")));
    assert!(parallel.smoothness_score < smooth.smoothness_score);
    Ok(())
}

#[test]
fn plans_ii_v_i_progression_and_emits_deterministic_json() -> Result<(), String> {
    let key = MusicalKey::new(PitchClass::new(0), ScaleMode::Major);
    let steps = vec![
        ChordStepInput {
            midi_notes: vec![50, 53, 57, 60],
            duration_beats: 4.0,
        },
        ChordStepInput {
            midi_notes: vec![55, 59, 62, 65],
            duration_beats: 4.0,
        },
        ChordStepInput {
            midi_notes: vec![48, 52, 55, 59],
            duration_beats: 4.0,
        },
    ];
    let plan_a = plan_progression(key, 120.0, &steps, true).map_err(err_str)?;
    let plan_b = plan_progression(key, 120.0, &steps, true).map_err(err_str)?;
    assert!(plan_a.is_fully_diatonic);
    assert_eq!(plan_a.diatonic_ratio, 1.0);
    assert_eq!(plan_a.total_beats, 12.0);
    assert_eq!(plan_a.steps.len(), 3);
    assert_eq!(plan_a.steps[0].roman_numeral, "ii7");
    assert_eq!(plan_a.steps[1].roman_numeral, "V7");
    assert_eq!(plan_a.steps[2].roman_numeral, "Imaj7");
    assert_eq!(plan_a.transitions.len(), 2);

    let json_a = plan_a.to_deterministic_json();
    let json_b = plan_b.to_deterministic_json();
    assert_eq!(json_a, json_b);
    assert!(json_a.starts_with("{\"key_tonic\":\"C\",\"key_mode\":\"major\""));
    assert!(json_a.contains("\"roman_numeral\":\"ii7\""));
    assert!(json_a.contains("\"roman_numeral\":\"V7\""));
    assert!(json_a.contains("\"roman_numeral\":\"Imaj7\""));

    let scale_json = key.scale_table_json();
    assert!(scale_json.contains("\"triad_symbol\":\"Bdim\""));
    assert!(scale_json.contains("\"seventh_symbol\":\"Bm7b5\""));

    let chord_json = recognize_chord(&[52, 60, 67])
        .map_err(err_str)?
        .to_deterministic_json();
    assert_eq!(
        chord_json,
        "{\"symbol\":\"C/E\",\"root\":\"C\",\"quality\":\"\",\"quality_zh\":\"大三和弦\",\"bass\":\"E\",\"inversion\":1,\"inversion_zh\":\"第一转位\",\"pitch_classes\":[\"C\",\"E\",\"G\"]}"
    );
    Ok(())
}
