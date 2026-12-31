use super::{
    ChordQuality, ChordSpec, ChordVoicingError, HarmonicFunction, KeyMode, KeySignature,
    ParallelKind, VoicingRange, VoicingSearchPolicy, analyze_progression, build_close_voicing,
    detect_parallel_motions, evaluate_transition, recognize_chord, recognize_chord_in_key,
    search_smooth_inversion, search_smooth_inversion_with_policy, voice_progression,
};

#[test]
fn recognizes_major_minor_dominant7_and_diminished7() -> Result<(), ChordVoicingError> {
    let c_maj = recognize_chord(&[60, 64, 67])?;
    assert_eq!(c_maj.chord.root_pc, 0);
    assert_eq!(c_maj.chord.quality, ChordQuality::Major);
    assert_eq!(c_maj.inversion, 0);
    assert_eq!(c_maj.symbol, "C");

    let a_min_first_inv = recognize_chord(&[60, 64, 69])?;
    assert_eq!(a_min_first_inv.chord.root_pc, 9);
    assert_eq!(a_min_first_inv.chord.quality, ChordQuality::Minor);
    assert_eq!(a_min_first_inv.inversion, 1);
    assert_eq!(a_min_first_inv.symbol, "Am");

    let g7_second_inv = recognize_chord(&[62, 65, 67, 71])?;
    assert_eq!(g7_second_inv.chord.root_pc, 7);
    assert_eq!(g7_second_inv.chord.quality, ChordQuality::Dominant7);
    assert_eq!(g7_second_inv.inversion, 2);
    assert_eq!(g7_second_inv.symbol, "G7");

    let b_dim7 = recognize_chord(&[59, 62, 65, 68])?;
    assert_eq!(b_dim7.chord.root_pc, 11);
    assert_eq!(b_dim7.chord.quality, ChordQuality::Diminished7);
    assert_eq!(b_dim7.inversion, 0);
    assert_eq!(b_dim7.symbol, "Bdim7");
    Ok(())
}

#[test]
fn recognizes_functional_degrees_in_c_major_and_a_minor() -> Result<(), ChordVoicingError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let d_i = recognize_chord_in_key(&[60, 64, 67], c_major)?;
    assert_eq!(d_i.roman_numeral, "I");
    assert_eq!(d_i.harmonic_function, HarmonicFunction::Tonic);

    let d_iv_64 = recognize_chord_in_key(&[60, 65, 69], c_major)?;
    assert_eq!(d_iv_64.roman_numeral, "IV64");
    assert_eq!(d_iv_64.harmonic_function, HarmonicFunction::Subdominant);

    let d_v65 = recognize_chord_in_key(&[59, 62, 65, 67], c_major)?;
    assert_eq!(d_v65.roman_numeral, "V65");
    assert_eq!(d_v65.harmonic_function, HarmonicFunction::Dominant);

    let d_vii_dim7 = recognize_chord_in_key(&[62, 65, 68, 71], c_major)?;
    assert_eq!(d_vii_dim7.analysis.chord.root_pc, 11);
    assert_eq!(d_vii_dim7.roman_numeral, "vii°65");
    assert_eq!(d_vii_dim7.harmonic_function, HarmonicFunction::Dominant);

    let a_minor = KeySignature::new(9, KeyMode::Minor)?;
    let m_i = recognize_chord_in_key(&[57, 60, 64], a_minor)?;
    assert_eq!(m_i.roman_numeral, "i");
    assert_eq!(m_i.harmonic_function, HarmonicFunction::Tonic);
    Ok(())
}

#[test]
fn searches_minimum_total_leap_inversion() -> Result<(), ChordVoicingError> {
    let range = VoicingRange::new(48, 84)?;
    let c_maj = vec![60, 64, 67];
    let f_maj = ChordSpec::new(5, ChordQuality::Major)?;
    let best = search_smooth_inversion(&c_maj, f_maj, range)?;
    assert_eq!(best.notes, vec![60, 65, 69]);
    assert_eq!(best.inversion, 2);
    assert_eq!(best.total_leap, 3);
    assert_eq!(best.common_tones, 1);

    let g7 = ChordSpec::new(7, ChordQuality::Dominant7)?;
    let best_g7 = search_smooth_inversion(&best.notes, g7, range)?;
    assert_eq!(best_g7.notes, vec![59, 62, 65, 67]);
    assert_eq!(best_g7.inversion, 1);
    Ok(())
}

#[test]
fn detects_parallel_fifths_and_octaves_accurately() -> Result<(), ChordVoicingError> {
    let fifths = detect_parallel_motions(&[60, 67], &[62, 69])?;
    assert_eq!(fifths.len(), 1);
    assert_eq!(fifths[0].kind, ParallelKind::Fifth);
    assert_eq!(fifths[0].lower_voice, 0);
    assert_eq!(fifths[0].upper_voice, 1);

    let octaves = detect_parallel_motions(&[60, 72], &[62, 74])?;
    assert_eq!(octaves.len(), 1);
    assert_eq!(octaves[0].kind, ParallelKind::Octave);

    let contrary = detect_parallel_motions(&[60, 67], &[62, 62])?;
    assert!(contrary.is_empty());

    let oblique = detect_parallel_motions(&[60, 67], &[60, 67])?;
    assert!(oblique.is_empty());
    Ok(())
}

#[test]
fn policy_penalizes_parallel_motion_when_searching() -> Result<(), ChordVoicingError> {
    let range = VoicingRange::new(48, 84)?;
    let prev = vec![60, 64, 67];
    let target = ChordSpec::new(2, ChordQuality::Minor)?;
    let cand_min = search_smooth_inversion(&prev, target, range)?;
    let cand_bal =
        search_smooth_inversion_with_policy(&prev, target, range, VoicingSearchPolicy::balanced())?;
    assert!(
        cand_bal.parallel_fifths + cand_bal.parallel_octaves
            <= cand_min.parallel_fifths + cand_min.parallel_octaves
    );
    Ok(())
}

#[test]
fn voices_and_scores_progression_deterministically() -> Result<(), ChordVoicingError> {
    let key = KeySignature::new(0, KeyMode::Major)?;
    let chords = vec![
        ChordSpec::new(0, ChordQuality::Major)?,
        ChordSpec::new(5, ChordQuality::Major)?,
        ChordSpec::new(7, ChordQuality::Dominant7)?,
        ChordSpec::new(0, ChordQuality::Major)?,
    ];
    let range = VoicingRange::default_keyboard();
    let voiced = voice_progression(&chords, 4, range, VoicingSearchPolicy::balanced())?;
    assert_eq!(voiced.len(), 4);
    let voicings: Vec<Vec<u8>> = voiced.iter().map(|c| c.notes.clone()).collect();

    let summary_a = analyze_progression(key, &voicings)?;
    let summary_b = analyze_progression(key, &voicings)?;
    assert_eq!(summary_a, summary_b);
    assert_eq!(summary_a.summary_hash, summary_b.summary_hash);
    assert_eq!(summary_a.chord_analyses.len(), 4);
    assert_eq!(summary_a.transitions.len(), 3);
    assert!(summary_a.score >= 75);
    assert_eq!(
        summary_a.function_counts.get(&HarmonicFunction::Tonic),
        Some(&2)
    );
    assert_eq!(
        summary_a
            .function_counts
            .get(&HarmonicFunction::Subdominant),
        Some(&1)
    );
    assert_eq!(
        summary_a.function_counts.get(&HarmonicFunction::Dominant),
        Some(&1)
    );
    assert!(!summary_a.grade_label_zh().is_empty());
    Ok(())
}

#[test]
fn validates_inputs_with_chinese_errors() -> Result<(), ChordVoicingError> {
    let empty_err = recognize_chord(&[]);
    assert_eq!(empty_err, Err(ChordVoicingError::EmptyNotes));
    if let Err(err) = empty_err {
        assert_eq!(err.to_string(), "音符列表不能为空");
    }

    let range_err = VoicingRange::new(80, 60);
    assert_eq!(
        range_err,
        Err(ChordVoicingError::InvalidRange {
            min_midi: 80,
            max_midi: 60
        })
    );
    if let Err(err) = range_err {
        assert!(err.to_string().contains("音域范围无效"));
    }

    let pc_err = KeySignature::new(12, KeyMode::Major);
    assert_eq!(
        pc_err,
        Err(ChordVoicingError::InvalidPitchClass { pitch_class: 12 })
    );

    let midi_err = evaluate_transition(&[60, 128], &[60, 64]);
    assert_eq!(
        midi_err,
        Err(ChordVoicingError::MidiNoteOutOfRange { note: 128 })
    );

    let unrecognized = recognize_chord(&[60, 61, 62]);
    assert!(matches!(
        unrecognized,
        Err(ChordVoicingError::UnrecognizedChord { .. })
    ));

    let empty_prog = analyze_progression(KeySignature::new(0, KeyMode::Major)?, &[]);
    assert_eq!(empty_prog, Err(ChordVoicingError::EmptyProgression));

    let bad_octave = build_close_voicing(ChordSpec::new(0, ChordQuality::Major)?, 0, 10);
    assert_eq!(
        bad_octave,
        Err(ChordVoicingError::InvalidOctave { octave: 10 })
    );
    Ok(())
}

#[test]
fn parallel_motion_lowers_progression_score() -> Result<(), ChordVoicingError> {
    let key = KeySignature::new(0, KeyMode::Major)?;
    let smooth = vec![vec![60, 64, 67], vec![60, 65, 69]];
    let parallel = vec![vec![60, 64, 67], vec![62, 66, 69]];
    let smooth_summary = analyze_progression(key, &smooth)?;
    let parallel_summary = analyze_progression(key, &parallel)?;
    assert!(parallel_summary.parallel_fifths_count >= 1);
    assert!(smooth_summary.score > parallel_summary.score);
    Ok(())
}
