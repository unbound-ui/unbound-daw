use super::{
    ClefKind, DiatonicLetter, InstrumentTransposition, KeyMode, KeyNormalizationPolicy,
    KeySignature, ScoreKeyClefError, SpelledPitch, build_transposed_part_spec,
    clamp_fifths_to_circle, convert_pitch_clef, normalize_enharmonic_fifths,
    optimal_spelling_for_midi, place_pitch_on_clef, recommend_clef_for_pitches,
    sounding_to_written_key, sounding_to_written_midi, verify_minimal_enharmonic_spelling,
    written_to_sounding_key, written_to_sounding_midi,
};

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn wind_and_string_transposition_roundtrip() -> Result<(), ScoreKeyClefError> {
    let instruments = [
        InstrumentTransposition::ConcertC,
        InstrumentTransposition::Flute,
        InstrumentTransposition::Piccolo,
        InstrumentTransposition::Oboe,
        InstrumentTransposition::Violin,
        InstrumentTransposition::Viola,
        InstrumentTransposition::Cello,
        InstrumentTransposition::DoubleBass,
        InstrumentTransposition::Bassoon,
        InstrumentTransposition::BbSoprano,
        InstrumentTransposition::BbTenor,
        InstrumentTransposition::EbSopranino,
        InstrumentTransposition::EbAlto,
        InstrumentTransposition::EbBaritone,
        InstrumentTransposition::FHorn,
        InstrumentTransposition::AClarinet,
    ];
    for inst in instruments {
        let written = sounding_to_written_midi(60, inst)?;
        let roundtrip = written_to_sounding_midi(written, inst)?;
        assert_eq!(roundtrip, 60);
    }
    assert_eq!(
        sounding_to_written_midi(58, InstrumentTransposition::BbSoprano)?,
        60
    );
    assert_eq!(
        sounding_to_written_midi(51, InstrumentTransposition::EbAlto)?,
        60
    );
    assert_eq!(
        sounding_to_written_midi(53, InstrumentTransposition::FHorn)?,
        60
    );
    assert_eq!(
        sounding_to_written_midi(57, InstrumentTransposition::AClarinet)?,
        60
    );
    Ok(())
}

#[test]
fn key_signature_conversion_and_circle_of_fifths_clamping() -> Result<(), ScoreKeyClefError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let bb_written = sounding_to_written_key(
        c_major,
        InstrumentTransposition::BbSoprano,
        KeyNormalizationPolicy::StrictClamp,
    )?;
    assert_eq!(bb_written.key.fifths, 2);
    assert!(!bb_written.was_adjusted);

    let a_written = sounding_to_written_key(
        KeySignature::new(3, KeyMode::Major)?,
        InstrumentTransposition::AClarinet,
        KeyNormalizationPolicy::StrictClamp,
    )?;
    assert_eq!(a_written.key.fifths, 0);

    let restored = written_to_sounding_key(
        bb_written.key,
        InstrumentTransposition::BbSoprano,
        KeyNormalizationPolicy::StrictClamp,
    )?;
    assert_eq!(restored.key, c_major);

    let f_sharp_major = KeySignature::new(6, KeyMode::Major)?;
    let clamped = sounding_to_written_key(
        f_sharp_major,
        InstrumentTransposition::BbSoprano,
        KeyNormalizationPolicy::StrictClamp,
    )?;
    assert_eq!(clamped.key.fifths, 7);
    assert!(clamped.was_adjusted);

    let wrapped = sounding_to_written_key(
        f_sharp_major,
        InstrumentTransposition::BbSoprano,
        KeyNormalizationPolicy::EnharmonicWrap,
    )?;
    assert_eq!(wrapped.key.fifths, -4);
    assert!(wrapped.was_adjusted);
    assert_eq!(wrapped.enharmonic_shift_cycles, -1);

    assert_eq!(clamp_fifths_to_circle(-10, KeyMode::Minor).key.fifths, -7);
    assert_eq!(
        normalize_enharmonic_fifths(-7, KeyMode::Major).key.fifths,
        5
    );
    assert_eq!(
        normalize_enharmonic_fifths(7, KeyMode::Major).key.fifths,
        -5
    );
    Ok(())
}

#[test]
fn clef_conversion_and_ledger_line_recommendation() -> Result<(), ScoreKeyClefError> {
    let c4 = SpelledPitch::new(DiatonicLetter::C, 0, 4)?;
    let on_alto = place_pitch_on_clef(c4, ClefKind::Alto)?;
    assert_eq!(on_alto.staff_position, 0);
    assert_eq!(on_alto.ledger_lines, 0);

    let on_treble = convert_pitch_clef(on_alto, ClefKind::Treble)?;
    assert_eq!(on_treble.staff_position, -6);
    assert_eq!(on_treble.ledger_lines, 1);

    let on_bass = convert_pitch_clef(on_alto, ClefKind::Bass)?;
    assert_eq!(on_bass.staff_position, 6);
    assert_eq!(on_bass.ledger_lines, 1);

    let low_cello = [
        SpelledPitch::new(DiatonicLetter::C, 0, 2)?,
        SpelledPitch::new(DiatonicLetter::G, 0, 2)?,
        SpelledPitch::new(DiatonicLetter::D, 0, 3)?,
    ];
    let best_low = recommend_clef_for_pitches(&low_cello, &[ClefKind::Treble, ClefKind::Bass])?;
    assert_eq!(best_low, ClefKind::Bass);

    let high_cello = [
        SpelledPitch::new(DiatonicLetter::A, 0, 3)?,
        SpelledPitch::new(DiatonicLetter::D, 0, 4)?,
        SpelledPitch::new(DiatonicLetter::G, 0, 4)?,
    ];
    let best_high = recommend_clef_for_pitches(&high_cello, &[ClefKind::Bass, ClefKind::Tenor])?;
    assert_eq!(best_high, ClefKind::Tenor);
    Ok(())
}

#[test]
fn enharmonic_minimal_accidental_verification() -> Result<(), ScoreKeyClefError> {
    let g_major = KeySignature::new(1, KeyMode::Major)?;
    let f_sharp = SpelledPitch::new(DiatonicLetter::F, 1, 4)?;
    let g_flat = SpelledPitch::new(DiatonicLetter::G, -1, 4)?;
    assert!(verify_minimal_enharmonic_spelling(f_sharp, g_major)?.is_minimal);
    let check_gb = verify_minimal_enharmonic_spelling(g_flat, g_major)?;
    assert!(!check_gb.is_minimal);
    assert_eq!(check_gb.suggested, f_sharp);
    assert!(contains_cjk(&check_gb.reason_zh));

    let f_major = KeySignature::new(-1, KeyMode::Major)?;
    let b_flat = SpelledPitch::new(DiatonicLetter::B, -1, 4)?;
    let a_sharp = SpelledPitch::new(DiatonicLetter::A, 1, 4)?;
    assert_eq!(optimal_spelling_for_midi(70, f_major)?, b_flat);
    assert!(!verify_minimal_enharmonic_spelling(a_sharp, f_major)?.is_minimal);

    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let b_double_sharp = SpelledPitch::new(DiatonicLetter::B, 2, 3)?;
    let check_bx = verify_minimal_enharmonic_spelling(b_double_sharp, c_major)?;
    assert!(!check_bx.is_minimal);
    assert!(check_bx.minimal_cost < check_bx.actual_cost);
    Ok(())
}

#[test]
fn deterministic_audit_hash_and_chinese_errors() -> Result<(), ScoreKeyClefError> {
    let key = KeySignature::new(-2, KeyMode::Major)?;
    let spec_a = build_transposed_part_spec(
        InstrumentTransposition::BbSoprano,
        key,
        &[58, 62, 65, 70],
        KeyNormalizationPolicy::EnharmonicWrap,
    )?;
    let spec_b = build_transposed_part_spec(
        InstrumentTransposition::BbSoprano,
        key,
        &[58, 62, 65, 70],
        KeyNormalizationPolicy::EnharmonicWrap,
    )?;
    assert_eq!(spec_a.audit_hash_u64, spec_b.audit_hash_u64);
    assert_eq!(spec_a.audit_hash_hex, spec_b.audit_hash_hex);
    assert_eq!(spec_a.audit_hash_hex.len(), 16);

    let spec_diff = build_transposed_part_spec(
        InstrumentTransposition::EbAlto,
        key,
        &[58, 62, 65, 70],
        KeyNormalizationPolicy::EnharmonicWrap,
    )?;
    assert_ne!(spec_a.audit_hash_u64, spec_diff.audit_hash_u64);

    let err_key = KeySignature::new(8, KeyMode::Major);
    assert!(err_key.is_err());
    if let Err(err) = err_key {
        let msg = err.to_string();
        assert!(contains_cjk(&msg));
        assert!(msg.contains("五度圈"));
    }

    let err_range = sounding_to_written_midi(120, InstrumentTransposition::EbBaritone);
    assert!(err_range.is_err());
    if let Err(err) = err_range {
        let msg = err.to_string();
        assert!(contains_cjk(&msg));
        assert!(msg.contains("越界"));
    }

    let err_perc = place_pitch_on_clef(
        SpelledPitch::new(DiatonicLetter::C, 0, 4)?,
        ClefKind::Percussion,
    );
    assert!(err_perc.is_err());
    if let Err(err) = err_perc {
        let msg = err.to_string();
        assert!(contains_cjk(&msg));
        assert!(msg.contains("打击乐"));
    }

    let err_empty = recommend_clef_for_pitches(&[], &[ClefKind::Treble]);
    assert!(err_empty.is_err());
    if let Err(err) = err_empty {
        assert!(contains_cjk(&err.to_string()));
    }
    Ok(())
}
