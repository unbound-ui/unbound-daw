use super::{
    Accidental, AccidentalResolutionConfig, DiatonicStep, DisplayedAccidental,
    EnharmonicPreference, KeyEnharmonicPolicy, KeyMode, KeySignature, ScoreNoteInput, SpelledPitch,
    TranspositionDirection, TranspositionInstrument, TranspositionSpecError,
    build_transposition_plan, choose_best_enharmonic_spelling, resolve_score_accidentals,
    transpose_key_signature, transpose_pitch_diatonic,
};

#[test]
fn test_key_signature_transposition_bb_eb_f_a() -> Result<(), TranspositionSpecError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;

    let bb_res = transpose_key_signature(
        c_major,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::StrictRange,
    )?;
    assert_eq!(bb_res.target_key.fifths(), 2);
    assert_eq!(bb_res.target_key.display_name_zh(), "D 大调");

    let eb_res = transpose_key_signature(
        c_major,
        TranspositionInstrument::Eb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::StrictRange,
    )?;
    assert_eq!(eb_res.target_key.fifths(), 3);
    assert_eq!(eb_res.target_key.display_name_zh(), "A 大调");

    let f_res = transpose_key_signature(
        c_major,
        TranspositionInstrument::F,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::StrictRange,
    )?;
    assert_eq!(f_res.target_key.fifths(), 1);
    assert_eq!(f_res.target_key.display_name_zh(), "G 大调");

    let a_res = transpose_key_signature(
        c_major,
        TranspositionInstrument::A,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::StrictRange,
    )?;
    assert_eq!(a_res.target_key.fifths(), -3);
    assert_eq!(a_res.target_key.display_name_zh(), "Eb 大调");

    let back_to_concert = transpose_key_signature(
        a_res.target_key,
        TranspositionInstrument::A,
        TranspositionDirection::WrittenToConcert,
        KeyEnharmonicPolicy::StrictRange,
    )?;
    assert_eq!(back_to_concert.target_key, c_major);
    Ok(())
}

#[test]
fn test_key_signature_enharmonic_simplification_and_strict_error()
-> Result<(), TranspositionSpecError> {
    let b_major = KeySignature::new(5, KeyMode::Major)?;

    let strict_err = transpose_key_signature(
        b_major,
        TranspositionInstrument::Eb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::StrictRange,
    );
    assert_eq!(
        strict_err,
        Err(TranspositionSpecError::ExcessiveKeyAccidentals {
            target_fifths: 8,
            max_allowed: 7,
        })
    );

    let simplified = transpose_key_signature(
        b_major,
        TranspositionInstrument::Eb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::SimplifyToRange,
    )?;
    assert_eq!(simplified.raw_fifths, 8);
    assert_eq!(simplified.target_key.fifths(), -4);
    assert!(simplified.enharmonic_simplified);
    assert_eq!(simplified.enharmonic_shift_fifths, -12);
    assert_eq!(simplified.target_key.display_name_zh(), "Ab 大调");

    let db_major = KeySignature::new(-5, KeyMode::Major)?;
    let a_inst_db = transpose_key_signature(
        db_major,
        TranspositionInstrument::A,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::SimplifyToRange,
    )?;
    assert_eq!(a_inst_db.raw_fifths, -8);
    assert_eq!(a_inst_db.target_key.fifths(), 4);
    assert_eq!(a_inst_db.enharmonic_shift_fifths, 12);
    assert_eq!(a_inst_db.target_key.display_name_zh(), "E 大调");

    let d_major = KeySignature::new(2, KeyMode::Major)?;
    let tie_flats = transpose_key_signature(
        KeySignature::new(4, KeyMode::Major)?,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::PreferFlatsAtTie,
    )?;
    assert_eq!(tie_flats.target_key.fifths(), -6);

    let tie_sharps = transpose_key_signature(
        d_major,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        KeyEnharmonicPolicy::PreferSharpsAtTie,
    )?;
    assert_eq!(tie_sharps.target_key.fifths(), 4);
    Ok(())
}

#[test]
fn test_diatonic_pitch_transposition_exact_intervals() -> Result<(), TranspositionSpecError> {
    let concert_c4 = SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4);

    let bb_written = transpose_pitch_diatonic(
        concert_c4,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        0,
        0,
    )?;
    assert_eq!(bb_written.display_code(), "D4");

    let eb_written = transpose_pitch_diatonic(
        concert_c4,
        TranspositionInstrument::Eb,
        TranspositionDirection::ConcertToWritten,
        0,
        0,
    )?;
    assert_eq!(eb_written.display_code(), "A4");

    let f_written = transpose_pitch_diatonic(
        concert_c4,
        TranspositionInstrument::F,
        TranspositionDirection::ConcertToWritten,
        0,
        0,
    )?;
    assert_eq!(f_written.display_code(), "G4");

    let a_written = transpose_pitch_diatonic(
        concert_c4,
        TranspositionInstrument::A,
        TranspositionDirection::ConcertToWritten,
        0,
        0,
    )?;
    assert_eq!(a_written.display_code(), "Eb4");

    let concert_fs4 = SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4);
    let a_written_fs = transpose_pitch_diatonic(
        concert_fs4,
        TranspositionInstrument::A,
        TranspositionDirection::ConcertToWritten,
        0,
        0,
    )?;
    assert_eq!(a_written_fs.display_code(), "A4");

    let tenor_sax_bb = transpose_pitch_diatonic(
        concert_c4,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        1,
        0,
    )?;
    assert_eq!(tenor_sax_bb.display_code(), "D5");
    Ok(())
}

#[test]
fn test_enharmonic_spelling_preference() -> Result<(), TranspositionSpecError> {
    let f_sharp_key = KeySignature::new(2, KeyMode::Major)?;
    let eb_flat_key = KeySignature::new(-3, KeyMode::Major)?;

    let in_d_major =
        choose_best_enharmonic_spelling(66, f_sharp_key, EnharmonicPreference::AutoByKey, false)?;
    assert_eq!(in_d_major.pitch.display_code(), "F#4");
    assert!(in_d_major.matches_key);

    let in_eb_major =
        choose_best_enharmonic_spelling(63, eb_flat_key, EnharmonicPreference::AutoByKey, false)?;
    assert_eq!(in_eb_major.pitch.display_code(), "Eb4");
    assert!(in_eb_major.matches_key);

    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let sharp_pref =
        choose_best_enharmonic_spelling(61, c_major, EnharmonicPreference::PreferSharps, false)?;
    assert_eq!(sharp_pref.pitch.display_code(), "C#4");

    let flat_pref =
        choose_best_enharmonic_spelling(61, c_major, EnharmonicPreference::PreferFlats, false)?;
    assert_eq!(flat_pref.pitch.display_code(), "Db4");
    Ok(())
}

#[test]
fn test_accidental_resolution_measure_tie_and_cautionary() -> Result<(), TranspositionSpecError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let config = AccidentalResolutionConfig::default();

    let notes = [
        ScoreNoteInput {
            note_id: 1,
            measure: 1,
            beat_tick: 0,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 2,
            measure: 1,
            beat_tick: 480,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Sharp, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 3,
            measure: 1,
            beat_tick: 960,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Natural, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 4,
            measure: 1,
            beat_tick: 1440,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::G, Accidental::Sharp, 4),
            tied_from_prev: false,
            tie_continues: true,
        },
        ScoreNoteInput {
            note_id: 5,
            measure: 2,
            beat_tick: 0,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::G, Accidental::Sharp, 4),
            tied_from_prev: true,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 6,
            measure: 2,
            beat_tick: 480,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::G, Accidental::Sharp, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 7,
            measure: 2,
            beat_tick: 960,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::F, Accidental::Natural, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 8,
            measure: 3,
            beat_tick: 0,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::G, Accidental::Natural, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
    ];

    let resolved = resolve_score_accidentals(&notes, c_major, &config)?;
    assert_eq!(resolved.len(), 8);
    assert_eq!(
        resolved[0].displayed_accidental,
        DisplayedAccidental::Printed(Accidental::Sharp)
    );
    assert_eq!(resolved[1].displayed_accidental, DisplayedAccidental::None);
    assert_eq!(
        resolved[2].displayed_accidental,
        DisplayedAccidental::Printed(Accidental::Natural)
    );
    assert_eq!(
        resolved[3].displayed_accidental,
        DisplayedAccidental::Printed(Accidental::Sharp)
    );
    assert_eq!(resolved[4].displayed_accidental, DisplayedAccidental::None);
    assert_eq!(resolved[5].displayed_accidental, DisplayedAccidental::None);
    assert_eq!(resolved[6].displayed_accidental, DisplayedAccidental::None);
    assert_eq!(
        resolved[7].displayed_accidental,
        DisplayedAccidental::Cautionary(Accidental::Natural)
    );
    Ok(())
}

#[test]
fn test_double_accidental_rewrite_and_transposition_plan() -> Result<(), TranspositionSpecError> {
    let f_major = KeySignature::new(-1, KeyMode::Major)?;
    let config = AccidentalResolutionConfig {
        allow_double_accidentals: false,
        enharmonic_preference: EnharmonicPreference::AutoByKey,
        key_policy: KeyEnharmonicPolicy::SimplifyToRange,
        cautionary_after_barline: true,
        cautionary_on_key_change: true,
    };

    let notes = [
        ScoreNoteInput {
            note_id: 10,
            measure: 1,
            beat_tick: 0,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::F, Accidental::DoubleSharp, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
        ScoreNoteInput {
            note_id: 11,
            measure: 1,
            beat_tick: 480,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicStep::B, Accidental::Flat, 4),
            tied_from_prev: false,
            tie_continues: false,
        },
    ];

    let plan = build_transposition_plan(
        &notes,
        f_major,
        TranspositionInstrument::Bb,
        TranspositionDirection::ConcertToWritten,
        0,
        &config,
    )?;

    assert_eq!(plan.key_result.target_key.fifths(), 1);
    assert_eq!(plan.key_result.target_key.display_name_zh(), "G 大调");
    assert_eq!(plan.resolved_notes.len(), 2);
    assert_eq!(plan.resolved_notes[0].written_pitch.display_code(), "A4");
    assert!(plan.resolved_notes[0].enharmonic_rewritten);
    assert_eq!(plan.resolved_notes[1].written_pitch.display_code(), "C5");
    assert_eq!(plan.enharmonic_rewrite_count, 1);
    Ok(())
}

#[test]
fn test_chinese_error_messages_and_boundary_validation() {
    let key_err = KeySignature::new(9, KeyMode::Major);
    assert!(key_err.is_err());
    if let Err(err) = key_err {
        assert!(err.to_string().contains("调号五度圈索引"));
    }

    let alter_err = Accidental::from_offset(3);
    assert!(alter_err.is_err());
    if let Err(err) = alter_err {
        assert!(err.to_string().contains("变音偏移量"));
    }

    let step_err = DiatonicStep::from_letter('H');
    assert!(step_err.is_err());
    if let Err(err) = step_err {
        assert!(err.to_string().contains("不支持的自然音级字母"));
    }

    let midi_err = SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 12).to_midi();
    assert!(midi_err.is_err());
    if let Err(err) = midi_err {
        assert!(err.to_string().contains("MIDI 音高超出有效范围"));
    }

    let measure_note = [ScoreNoteInput {
        note_id: 1,
        measure: 0,
        beat_tick: 0,
        voice: 0,
        pitch: SpelledPitch::new(DiatonicStep::C, Accidental::Natural, 4),
        tied_from_prev: false,
        tie_continues: false,
    }];
    let key_res = KeySignature::new(0, KeyMode::Major);
    if let Ok(key) = key_res {
        let m_err =
            resolve_score_accidentals(&measure_note, key, &AccidentalResolutionConfig::default());
        assert!(m_err.is_err());
        if let Err(err) = m_err {
            assert!(err.to_string().contains("小节号必须从 1 开始"));
        }
    }
}
