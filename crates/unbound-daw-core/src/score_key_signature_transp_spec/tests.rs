use super::*;

#[test]
fn key_signature_circle_of_fifths_and_names() -> Result<(), KeyTranspError> {
    let g_maj = KeySignature::new(1, KeyMode::Major)?;
    assert_eq!(g_maj.letter_alter(DiatonicLetter::F), Alter::Sharp);
    assert_eq!(g_maj.letter_alter(DiatonicLetter::C), Alter::Natural);
    assert_eq!(g_maj.display_name_zh(), "G 大调");

    let eb_maj = KeySignature::new(-3, KeyMode::Major)?;
    assert_eq!(eb_maj.letter_alter(DiatonicLetter::B), Alter::Flat);
    assert_eq!(eb_maj.letter_alter(DiatonicLetter::E), Alter::Flat);
    assert_eq!(eb_maj.letter_alter(DiatonicLetter::A), Alter::Flat);
    assert_eq!(eb_maj.letter_alter(DiatonicLetter::D), Alter::Natural);
    assert_eq!(eb_maj.display_name_zh(), "E♭ 大调");

    let rel_c_min = eb_maj.relative();
    assert_eq!(rel_c_min.mode(), KeyMode::Minor);
    assert_eq!(rel_c_min.display_name_zh(), "C 小调");

    let par_c_maj = rel_c_min.parallel();
    assert_eq!(par_c_maj, Some(KeySignature::c_major()));

    let c_sharp_maj = KeySignature::new(7, KeyMode::Major)?;
    let db_maj = c_sharp_maj.simplify_enharmonic();
    assert_eq!(db_maj.fifths(), -5);
    assert_eq!(db_maj.display_name_zh(), "D♭ 大调");

    assert!(KeySignature::new(8, KeyMode::Major).is_err());
    assert!(KeySignature::new(-8, KeyMode::Minor).is_err());
    Ok(())
}

#[test]
fn key_signature_transposition_and_diff() -> Result<(), KeyTranspError> {
    let c_maj = KeySignature::c_major();
    let d_maj = c_maj.transpose_by_fifths(2)?;
    assert_eq!(d_maj.display_name_zh(), "D 大调");

    let f_sharp_maj = c_maj.transpose_by_semitones(6, false)?;
    assert_eq!(f_sharp_maj.fifths(), 6);
    let gb_maj = c_maj.transpose_by_semitones(6, true)?;
    assert_eq!(gb_maj.fifths(), -6);

    let diffs = key_signature_diff_letters(c_maj, d_maj);
    assert_eq!(
        diffs,
        vec![
            (DiatonicLetter::C, Alter::Natural, Alter::Sharp),
            (DiatonicLetter::F, Alter::Natural, Alter::Sharp),
        ]
    );
    Ok(())
}

#[test]
fn spelled_pitch_midi_and_enharmonics() -> Result<(), KeyTranspError> {
    let c4 = SpelledPitch::new(DiatonicLetter::C, Alter::Natural, 4)?;
    assert_eq!(c4.to_midi()?, 60);
    assert_eq!(c4.format_scientific(), "C4");

    let b_sharp_3 = SpelledPitch::new(DiatonicLetter::B, Alter::Sharp, 3)?;
    assert!(c4.is_enharmonic_with(b_sharp_3)?);

    let f_sharp_4 =
        SpelledPitch::from_midi_in_key(66, KeySignature::new(1, KeyMode::Major)?, false)?;
    assert_eq!(f_sharp_4.format_scientific(), "F#4");

    let gb_4 = SpelledPitch::from_midi_in_key(66, KeySignature::new(-4, KeyMode::Major)?, true)?;
    assert_eq!(gb_4.format_scientific(), "Gb4");

    let g_double_flat_4 = SpelledPitch::new(DiatonicLetter::G, Alter::DoubleFlat, 4)?;
    let simplified = g_double_flat_4.simplify_enharmonic(KeySignature::c_major())?;
    assert_eq!(simplified.format_scientific(), "F4");
    Ok(())
}

#[test]
fn transposing_instruments_roundtrip() -> Result<(), KeyTranspError> {
    let clarinet = TransposingInstrument::bb_clarinet();
    let concert_c = SpelledPitch::new(DiatonicLetter::C, Alter::Natural, 4)?;
    let written = clarinet.concert_to_written_pitch(concert_c)?;
    assert_eq!(written.format_scientific(), "D4");
    let back = clarinet.written_to_concert_pitch(written)?;
    assert_eq!(back, concert_c);

    let concert_key = KeySignature::new(-2, KeyMode::Major)?;
    let written_key = clarinet.concert_to_written_key(concert_key, false)?;
    assert_eq!(written_key, KeySignature::c_major());

    let horn = TransposingInstrument::f_horn();
    let horn_written = horn.concert_to_written_pitch(concert_c)?;
    assert_eq!(horn_written.format_scientific(), "G4");
    assert_eq!(horn.written_to_concert_pitch(horn_written)?, concert_c);

    assert!(TransposingInstrument::new("   ", TransposeInterval::new(0, 0)?).is_err());
    Ok(())
}

#[test]
fn accidental_resolution_and_cross_measure_courtesy() -> Result<(), KeyTranspError> {
    let g_maj = KeySignature::new(1, KeyMode::Major)?;
    let mut resolver = AccidentalResolver::new(g_maj, true);
    let seq = vec![
        NoteSpellingInput {
            measure: 1,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Sharp, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
        NoteSpellingInput {
            measure: 1,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Natural, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
        NoteSpellingInput {
            measure: 1,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Natural, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
        NoteSpellingInput {
            measure: 2,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Sharp, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
        NoteSpellingInput {
            measure: 2,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Sharp, 4)?,
            is_tied_from_prev: true,
            force_cautionary: false,
        },
    ];
    let resolved = resolver.resolve_sequence(&seq)?;
    assert_eq!(resolved[0].display, AccidentalDisplay::Hidden);
    assert_eq!(
        resolved[1].display,
        AccidentalDisplay::Explicit(Alter::Natural)
    );
    assert_eq!(resolved[2].display, AccidentalDisplay::Hidden);
    assert_eq!(
        resolved[3].display,
        AccidentalDisplay::Cautionary(Alter::Sharp)
    );
    assert_eq!(resolved[4].display, AccidentalDisplay::Hidden);
    Ok(())
}

#[test]
fn transpose_measure_sequence_preserves_resolution() -> Result<(), KeyTranspError> {
    let c_maj = KeySignature::c_major();
    let interval = TransposeInterval::from_semitones_fifths(2, false)?;
    let inputs = vec![
        NoteSpellingInput {
            measure: 1,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Natural, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
        NoteSpellingInput {
            measure: 1,
            voice: 0,
            pitch: SpelledPitch::new(DiatonicLetter::F, Alter::Sharp, 4)?,
            is_tied_from_prev: false,
            force_cautionary: false,
        },
    ];
    let (new_key, resolved) = transpose_measure_sequence(c_maj, interval, &inputs, false, true)?;
    assert_eq!(new_key.display_name_zh(), "D 大调");
    assert_eq!(resolved[0].pitch.format_scientific(), "G4");
    assert_eq!(resolved[0].display, AccidentalDisplay::Hidden);
    assert_eq!(resolved[1].pitch.format_scientific(), "G#4");
    assert_eq!(
        resolved[1].display,
        AccidentalDisplay::Explicit(Alter::Sharp)
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = KeyTranspError::InvalidFifths(9);
    assert!(err.to_string().contains("调号五度圈索引"));
    let err2 = KeyTranspError::InvalidMeasure(0);
    assert!(err2.to_string().contains("小节编号"));
    let err3 = KeyTranspError::EmptyInstrumentName;
    assert!(err3.to_string().contains("移调乐器名称"));
}
