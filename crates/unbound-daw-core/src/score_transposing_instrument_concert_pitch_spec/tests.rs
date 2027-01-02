use super::{
    Accidental, ExplicitAccidentalDisplay, InstrumentPresetId, KeyMode, KeySignature,
    KeySignatureNotationMode, KeySimplificationPolicy, PitchLetter, PitchSpelling,
    TranspositionError, TranspositionInterval, concert_to_written_pitch,
    convert_measure_concert_to_written, list_keyless_preset_ids, lookup_preset_by_code,
    map_concert_key_to_written, orchestral_instrument_presets, simplify_fifths_for_policy,
    verify_key_round_trip, verify_pitch_bidirectional, written_to_concert_pitch,
};

#[test]
fn test_bb_clarinet_and_trumpet_exact_diatonic_transposition() -> Result<(), TranspositionError> {
    let presets = orchestral_instrument_presets();
    let trumpet = match presets.get(&InstrumentPresetId::TrumpetInBb) {
        Some(spec) => spec,
        None => {
            return Err(TranspositionError::UnknownPreset {
                preset_key: "trumpet_bb".to_string(),
            });
        }
    };
    let clarinet = lookup_preset_by_code("clarinet_bb")?;
    assert_eq!(trumpet.transposition, clarinet.transposition);
    assert_eq!(trumpet.transposition.concert_to_written_fifths_delta(), 2);

    let concert_bb3 = PitchSpelling::new(PitchLetter::B, Accidental::Flat, 3)?;
    let written_c4 = concert_to_written_pitch(concert_bb3, trumpet.transposition, 0)?;
    assert_eq!(
        written_c4,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    assert_eq!(written_c4.midi_semitone(), 60);
    assert_eq!(concert_bb3.midi_semitone(), 58);

    let concert_f_sharp4 = PitchSpelling::new(PitchLetter::F, Accidental::Sharp, 4)?;
    let written_g_sharp4 = concert_to_written_pitch(concert_f_sharp4, trumpet.transposition, 0)?;
    assert_eq!(
        written_g_sharp4,
        PitchSpelling::new(PitchLetter::G, Accidental::Sharp, 4)?
    );

    let concert_g_flat4 = PitchSpelling::new(PitchLetter::G, Accidental::Flat, 4)?;
    let written_a_flat4 = concert_to_written_pitch(concert_g_flat4, trumpet.transposition, 0)?;
    assert_eq!(
        written_a_flat4,
        PitchSpelling::new(PitchLetter::A, Accidental::Flat, 4)?
    );

    let restored = written_to_concert_pitch(written_a_flat4, trumpet.transposition, 0)?;
    assert_eq!(restored, concert_g_flat4);
    Ok(())
}

#[test]
fn test_eb_sax_f_horn_a_clarinet_g_alto_flute_and_octave_presets() -> Result<(), TranspositionError>
{
    let alto_sax = lookup_preset_by_code("alto_sax_eb")?;
    let concert_eb3 = PitchSpelling::new(PitchLetter::E, Accidental::Flat, 3)?;
    let sax_written = concert_to_written_pitch(concert_eb3, alto_sax.transposition, 0)?;
    assert_eq!(
        sax_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    assert_eq!(alto_sax.transposition.concert_to_written_fifths_delta(), 3);

    let horn_f = lookup_preset_by_code("horn_f")?;
    let concert_f3 = PitchSpelling::new(PitchLetter::F, Accidental::Natural, 3)?;
    let horn_written = concert_to_written_pitch(concert_f3, horn_f.transposition, 0)?;
    assert_eq!(
        horn_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    assert_eq!(horn_f.transposition.concert_to_written_fifths_delta(), 1);

    let clarinet_a = lookup_preset_by_code("clarinet_a")?;
    let concert_a3 = PitchSpelling::new(PitchLetter::A, Accidental::Natural, 3)?;
    let clarinet_a_written = concert_to_written_pitch(concert_a3, clarinet_a.transposition, 0)?;
    assert_eq!(
        clarinet_a_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    assert_eq!(
        clarinet_a.transposition.concert_to_written_fifths_delta(),
        -3
    );

    let alto_flute_g = lookup_preset_by_code("alto_flute_g")?;
    let concert_g3 = PitchSpelling::new(PitchLetter::G, Accidental::Natural, 3)?;
    let flute_g_written = concert_to_written_pitch(concert_g3, alto_flute_g.transposition, 0)?;
    assert_eq!(
        flute_g_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    assert_eq!(
        alto_flute_g.transposition.concert_to_written_fifths_delta(),
        -1
    );

    let piccolo = lookup_preset_by_code("piccolo")?;
    assert!(piccolo.transposition.is_octave_only());
    let concert_c6 = PitchSpelling::new(PitchLetter::C, Accidental::Natural, 6)?;
    let piccolo_written = concert_to_written_pitch(concert_c6, piccolo.transposition, 0)?;
    assert_eq!(
        piccolo_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 5)?
    );

    let double_bass = lookup_preset_by_code("double_bass")?;
    assert!(double_bass.transposition.is_octave_only());
    let concert_e2 = PitchSpelling::new(PitchLetter::E, Accidental::Natural, 2)?;
    let bass_written = concert_to_written_pitch(concert_e2, double_bass.transposition, 0)?;
    assert_eq!(
        bass_written,
        PitchSpelling::new(PitchLetter::E, Accidental::Natural, 3)?
    );

    let glockenspiel = lookup_preset_by_code("glockenspiel")?;
    assert!(glockenspiel.transposition.is_octave_only());
    let glock_written = concert_to_written_pitch(concert_c6, glockenspiel.transposition, 0)?;
    assert_eq!(
        glock_written,
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?
    );
    Ok(())
}

#[test]
fn test_key_signature_enharmonic_simplification_over_seven_and_csharp_to_db()
-> Result<(), TranspositionError> {
    let (db_fifths, csharp_cycles) =
        simplify_fifths_for_policy(7, KeySimplificationPolicy::SimplifySevenAccidentals)?;
    assert_eq!(db_fifths, -5);
    assert_eq!(csharp_cycles, -1);

    let (b_fifths, cb_cycles) =
        simplify_fifths_for_policy(-7, KeySimplificationPolicy::SimplifySevenAccidentals)?;
    assert_eq!(b_fifths, 5);
    assert_eq!(cb_cycles, 1);

    let (strict_seven, strict_cycles) =
        simplify_fifths_for_policy(7, KeySimplificationPolicy::StrictSevenLimit)?;
    assert_eq!(strict_seven, 7);
    assert_eq!(strict_cycles, 0);

    let (prefer_flat_six, _) =
        simplify_fifths_for_policy(6, KeySimplificationPolicy::PreferFlatsAtSix)?;
    assert_eq!(prefer_flat_six, -6);

    let (prefer_sharp_six, _) =
        simplify_fifths_for_policy(-6, KeySimplificationPolicy::PreferSharpsAtSix)?;
    assert_eq!(prefer_sharp_six, 6);

    let trumpet = lookup_preset_by_code("trumpet_bb")?;
    let concert_b_major = KeySignature::new(5, KeyMode::Major)?;
    let mapped_csharp = map_concert_key_to_written(
        concert_b_major,
        &trumpet,
        None,
        Some(KeySimplificationPolicy::SimplifySevenAccidentals),
    )?;
    assert_eq!(mapped_csharp.raw_written_fifths, 7);
    assert_eq!(mapped_csharp.displayed_written_key.fifths, -5);
    assert_eq!(
        mapped_csharp.displayed_written_key.display_name_zh(),
        "Db 大调"
    );
    assert!(mapped_csharp.was_enharmonically_simplified);
    assert_eq!(mapped_csharp.enharmonic_diatonic_shift, 1);

    let concert_f_sharp_major = KeySignature::new(6, KeyMode::Major)?;
    let mapped_over_seven = map_concert_key_to_written(
        concert_f_sharp_major,
        &trumpet,
        None,
        Some(KeySimplificationPolicy::StrictSevenLimit),
    )?;
    assert_eq!(mapped_over_seven.raw_written_fifths, 8);
    assert_eq!(mapped_over_seven.displayed_written_key.fifths, -4);
    assert_eq!(
        mapped_over_seven.displayed_written_key.display_name_zh(),
        "Ab 大调"
    );
    assert!(mapped_over_seven.was_enharmonically_simplified);
    assert!(mapped_over_seven.diagnostic_zh.contains("自动等音简化"));

    let clarinet_a = lookup_preset_by_code("clarinet_a")?;
    let concert_gb_major = KeySignature::new(-6, KeyMode::Major)?;
    let mapped_under_minus_seven = map_concert_key_to_written(
        concert_gb_major,
        &clarinet_a,
        None,
        Some(KeySimplificationPolicy::StrictSevenLimit),
    )?;
    assert_eq!(mapped_under_minus_seven.raw_written_fifths, -9);
    assert_eq!(mapped_under_minus_seven.displayed_written_key.fifths, 3);
    assert_eq!(
        mapped_under_minus_seven
            .displayed_written_key
            .display_name_zh(),
        "A 大调"
    );
    assert_eq!(mapped_under_minus_seven.enharmonic_diatonic_shift, -1);
    Ok(())
}

#[test]
fn test_keyless_horn_and_timpani_notation_mode() -> Result<(), TranspositionError> {
    let keyless_ids = list_keyless_preset_ids();
    assert!(keyless_ids.contains(&InstrumentPresetId::HornInF));
    assert!(keyless_ids.contains(&InstrumentPresetId::Timpani));
    assert!(!keyless_ids.contains(&InstrumentPresetId::TrumpetInBb));

    let horn = lookup_preset_by_code("horn_f")?;
    let concert_eb_major = KeySignature::new(-3, KeyMode::Major)?;
    let notes = [
        PitchSpelling::new(PitchLetter::E, Accidental::Flat, 4)?,
        PitchSpelling::new(PitchLetter::E, Accidental::Flat, 4)?,
        PitchSpelling::new(PitchLetter::E, Accidental::Natural, 4)?,
    ];
    let report = convert_measure_concert_to_written(&notes, &horn, concert_eb_major, None, None)?;
    assert_eq!(
        report.key_mapping.notation_mode,
        KeySignatureNotationMode::KeylessAccidentalOnly
    );
    assert_eq!(report.key_mapping.displayed_written_key.fifths, 0);
    assert_eq!(report.key_mapping.implied_written_key.fifths, -2);
    assert_eq!(report.notes.len(), 3);
    assert_eq!(
        report.notes[0].written_pitch,
        PitchSpelling::new(PitchLetter::B, Accidental::Flat, 4)?
    );
    assert_eq!(
        report.notes[0].displayed_accidental,
        ExplicitAccidentalDisplay::ShowFlat
    );
    assert_eq!(
        report.notes[1].displayed_accidental,
        ExplicitAccidentalDisplay::HiddenByKeyOrBar
    );
    assert_eq!(
        report.notes[2].written_pitch,
        PitchSpelling::new(PitchLetter::B, Accidental::Natural, 4)?
    );
    assert_eq!(
        report.notes[2].displayed_accidental,
        ExplicitAccidentalDisplay::ShowNatural
    );
    assert!(report.round_trip_verified);
    assert_eq!(report.out_of_range_count, 0);

    let timpani = lookup_preset_by_code("timpani")?;
    let timpani_notes = [
        PitchSpelling::new(PitchLetter::B, Accidental::Flat, 2)?,
        PitchSpelling::new(PitchLetter::F, Accidental::Natural, 3)?,
    ];
    let timpani_report =
        convert_measure_concert_to_written(&timpani_notes, &timpani, concert_eb_major, None, None)?;
    assert_eq!(timpani_report.key_mapping.displayed_written_key.fifths, 0);
    assert_eq!(timpani_report.notes[0].written_pitch, timpani_notes[0]);
    assert_eq!(
        timpani_report.notes[0].displayed_accidental,
        ExplicitAccidentalDisplay::ShowFlat
    );
    assert_eq!(
        timpani_report.notes[1].displayed_accidental,
        ExplicitAccidentalDisplay::HiddenByKeyOrBar
    );
    Ok(())
}

#[test]
fn test_bidirectional_reversibility_across_all_presets_and_keys() -> Result<(), TranspositionError>
{
    let presets = orchestral_instrument_presets();
    assert_eq!(presets.len(), 15);
    let test_pitches = [
        PitchSpelling::new(PitchLetter::C, Accidental::Natural, 4)?,
        PitchSpelling::new(PitchLetter::F, Accidental::Sharp, 4)?,
        PitchSpelling::new(PitchLetter::B, Accidental::Flat, 3)?,
        PitchSpelling::new(PitchLetter::E, Accidental::Flat, 4)?,
    ];
    for spec in presets.values() {
        for fifths in -7..=7 {
            let key = KeySignature::new(fifths, KeyMode::Major)?;
            assert!(verify_key_round_trip(key, spec, None)?);
            let minor_key = KeySignature::new(fifths, KeyMode::Minor)?;
            assert!(!minor_key.display_name_zh().is_empty());
        }
        let concert_key = KeySignature::new(5, KeyMode::Major)?;
        for &pitch in &test_pitches {
            let verification = verify_pitch_bidirectional(pitch, spec, concert_key, None, None)?;
            assert!(verification.exact_match);
            assert_eq!(verification.restored_concert, pitch);
            assert!(verification.diagnostic_zh.contains("双向可逆校验通过"));
        }
    }

    let trumpet = lookup_preset_by_code("trumpet_bb")?;
    let concert_view = verify_pitch_bidirectional(
        PitchSpelling::new(PitchLetter::D, Accidental::Sharp, 4)?,
        &trumpet,
        KeySignature::new(4, KeyMode::Major)?,
        Some(KeySignatureNotationMode::ConcertScoreDisplay),
        None,
    )?;
    assert_eq!(concert_view.written_output, concert_view.concert_input);
    Ok(())
}

#[test]
fn test_range_diagnostics_and_chinese_error_messages() -> Result<(), TranspositionError> {
    let trumpet = lookup_preset_by_code("trumpet_bb")?;
    let too_low = PitchSpelling::new(PitchLetter::C, Accidental::Natural, 2)?;
    let too_high = PitchSpelling::new(PitchLetter::G, Accidental::Natural, 7)?;
    let report = convert_measure_concert_to_written(
        &[too_low, too_high],
        &trumpet,
        KeySignature::new(0, KeyMode::Major)?,
        None,
        None,
    )?;
    assert_eq!(report.out_of_range_count, 2);
    assert!(report.diagnostic_zh.contains("超出常规演奏音域"));
    assert!(report.notes[0].range_warning_zh.is_some());
    assert!(report.notes[1].range_warning_zh.is_some());

    let bad_letter = PitchLetter::from_index(9);
    assert!(matches!(
        bad_letter,
        Err(TranspositionError::InvalidDiatonicLetterIndex { index: 9 })
    ));
    if let Err(err) = bad_letter {
        assert!(err.to_string().contains("自然音级索引无效"));
    }

    let bad_accidental = Accidental::from_semitone_offset(3);
    assert!(matches!(
        bad_accidental,
        Err(TranspositionError::AccidentalOutOfRange { offset: 3 })
    ));
    if let Err(err) = bad_accidental {
        assert!(err.to_string().contains("变音记号半音偏移超出"));
    }

    let bad_octave = PitchSpelling::new(PitchLetter::C, Accidental::Natural, 10);
    assert!(matches!(
        bad_octave,
        Err(TranspositionError::OctaveOutOfRange { octave: 10 })
    ));

    let bad_key = KeySignature::new(9, KeyMode::Major);
    assert!(matches!(
        bad_key,
        Err(TranspositionError::KeySignatureFifthsOutOfRange { fifths: 9 })
    ));

    let bad_interval = TranspositionInterval::new(1, 10);
    assert!(matches!(
        bad_interval,
        Err(TranspositionError::InvalidTranspositionInterval { .. })
    ));

    let bad_simplify = simplify_fifths_for_policy(30, KeySimplificationPolicy::StrictSevenLimit);
    assert!(matches!(
        bad_simplify,
        Err(TranspositionError::EnharmonicSimplificationFailed { raw_fifths: 30 })
    ));

    let bad_preset = lookup_preset_by_code("nonexistent_instrument");
    assert!(matches!(
        bad_preset,
        Err(TranspositionError::UnknownPreset { .. })
    ));
    if let Err(err) = bad_preset {
        assert!(err.to_string().contains("未找到指定的移调乐器预设"));
    }
    Ok(())
}
