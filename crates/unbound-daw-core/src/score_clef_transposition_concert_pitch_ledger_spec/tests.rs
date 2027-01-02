use super::*;

#[test]
fn round_trip_all_transposing_instruments_lossless() -> Result<(), SpecError> {
    let samples = [
        SpelledPitch::new(NoteLetter::C, 0, 4)?,
        SpelledPitch::new(NoteLetter::F, 1, 5)?,
        SpelledPitch::new(NoteLetter::B, -1, 4)?,
        SpelledPitch::new(NoteLetter::E, 0, 5)?,
        SpelledPitch::new(NoteLetter::A, -1, 4)?,
        SpelledPitch::new(NoteLetter::D, 1, 4)?,
    ];

    for instrument in TransposingInstrument::all_presets() {
        for &concert in &samples {
            let written = concert_to_written(concert, instrument)?;
            let back = written_to_concert(written, instrument)?;
            assert_eq!(back, concert);
        }
    }
    Ok(())
}

#[test]
fn known_instrument_pitch_mappings_exact() -> Result<(), SpecError> {
    let c4 = SpelledPitch::new(NoteLetter::C, 0, 4)?;
    let bb3 = SpelledPitch::new(NoteLetter::B, -1, 3)?;
    let f3 = SpelledPitch::new(NoteLetter::F, 0, 3)?;
    let a3 = SpelledPitch::new(NoteLetter::A, 0, 3)?;
    let g3 = SpelledPitch::new(NoteLetter::G, 0, 3)?;
    let eb3 = SpelledPitch::new(NoteLetter::E, -1, 3)?;
    let eb4 = SpelledPitch::new(NoteLetter::E, -1, 4)?;
    let bb2 = SpelledPitch::new(NoteLetter::B, -1, 2)?;
    let eb2 = SpelledPitch::new(NoteLetter::E, -1, 2)?;

    assert_eq!(
        written_to_concert(c4, TransposingInstrument::BbClarinet)?,
        bb3
    );
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::BbTenorSax)?,
        bb2
    );
    assert_eq!(written_to_concert(c4, TransposingInstrument::FHorn)?, f3);
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::AClarinet)?,
        a3
    );
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::GAltoFlute)?,
        g3
    );
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::EbAltoSax)?,
        eb3
    );
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::EbClarinet)?,
        eb4
    );
    assert_eq!(
        written_to_concert(c4, TransposingInstrument::EbBaritoneSax)?,
        eb2
    );
    Ok(())
}

#[test]
fn key_signature_bidirectional_for_common_transpositions() -> Result<(), SpecError> {
    let c_major = KeySignature::new(0)?;
    let d_major = KeySignature::new(2)?;
    let g_major = KeySignature::new(1)?;
    let f_major = KeySignature::new(-1)?;
    let a_major = KeySignature::new(3)?;
    let eb_major = KeySignature::new(-3)?;

    assert_eq!(
        convert_key_concert_to_written(c_major, TransposingInstrument::BbTrumpet)?,
        d_major
    );
    assert_eq!(
        convert_key_written_to_concert(d_major, TransposingInstrument::BbTrumpet)?,
        c_major
    );
    assert_eq!(
        convert_key_concert_to_written(c_major, TransposingInstrument::FHorn)?,
        g_major
    );
    assert_eq!(
        convert_key_concert_to_written(c_major, TransposingInstrument::GAltoFlute)?,
        f_major
    );
    assert_eq!(
        convert_key_concert_to_written(c_major, TransposingInstrument::EbAltoSax)?,
        a_major
    );
    assert_eq!(
        convert_key_concert_to_written(c_major, TransposingInstrument::AClarinet)?,
        eb_major
    );

    let f_sharp_concert = KeySignature::new(6)?;
    let written_ext =
        convert_key_concert_to_written(f_sharp_concert, TransposingInstrument::EbAltoSax)?;
    assert_eq!(written_ext.fifths(), 9);
    let normalized = written_ext.enharmonic_normalize()?;
    assert_eq!(normalized.fifths(), -3);
    Ok(())
}

#[test]
fn ledger_lines_calculated_for_treble_bass_alto_tenor() -> Result<(), SpecError> {
    let e4 = SpelledPitch::new(NoteLetter::E, 0, 4)?;
    let c4 = SpelledPitch::new(NoteLetter::C, 0, 4)?;
    let a3 = SpelledPitch::new(NoteLetter::A, 0, 3)?;
    let a5 = SpelledPitch::new(NoteLetter::A, 0, 5)?;
    let c6 = SpelledPitch::new(NoteLetter::C, 0, 6)?;
    let c2 = SpelledPitch::new(NoteLetter::C, 0, 2)?;

    assert_eq!(calculate_ledger_lines(e4, ClefKind::Treble).total(), 0);
    assert_eq!(calculate_ledger_lines(c4, ClefKind::Treble).below(), 1);
    assert_eq!(calculate_ledger_lines(a3, ClefKind::Treble).below(), 2);
    assert_eq!(calculate_ledger_lines(a5, ClefKind::Treble).above(), 1);
    assert_eq!(calculate_ledger_lines(c6, ClefKind::Treble).above(), 2);
    assert_eq!(calculate_ledger_lines(c4, ClefKind::Bass).above(), 1);
    assert_eq!(calculate_ledger_lines(c2, ClefKind::Bass).below(), 2);
    assert_eq!(calculate_ledger_lines(c4, ClefKind::Alto).total(), 0);
    assert_eq!(calculate_ledger_lines(c4, ClefKind::Tenor).total(), 0);
    Ok(())
}

#[test]
fn octave_clefs_reduce_extreme_ledger_lines() -> Result<(), SpecError> {
    let high_c7 = SpelledPitch::new(NoteLetter::C, 0, 7)?;
    let low_e1 = SpelledPitch::new(NoteLetter::E, 0, 1)?;
    assert!(
        calculate_ledger_lines(high_c7, ClefKind::Treble8va).above()
            < calculate_ledger_lines(high_c7, ClefKind::Treble).above()
    );
    assert!(
        calculate_ledger_lines(low_e1, ClefKind::Bass8vb).below()
            < calculate_ledger_lines(low_e1, ClefKind::Bass).below()
    );
    Ok(())
}

#[test]
fn hysteresis_suppresses_single_note_jitter_then_switches_when_sustained() -> Result<(), SpecError>
{
    let policy = ClefSwitchPolicy::default_orchestral();
    let windows = vec![
        ScoreWindow {
            measure_index: 1,
            pitches: vec![
                SpelledPitch::new(NoteLetter::G, 0, 4)?,
                SpelledPitch::new(NoteLetter::B, 0, 4)?,
            ],
        },
        ScoreWindow {
            measure_index: 2,
            pitches: vec![
                SpelledPitch::new(NoteLetter::A, 0, 2)?,
                SpelledPitch::new(NoteLetter::C, 0, 3)?,
            ],
        },
        ScoreWindow {
            measure_index: 3,
            pitches: vec![
                SpelledPitch::new(NoteLetter::C, 0, 2)?,
                SpelledPitch::new(NoteLetter::E, 0, 2)?,
            ],
        },
    ];

    let plan = recommend_clef_switches(&windows, ClefKind::Treble, &policy)?;
    assert_eq!(plan.decisions.len(), 3);
    assert_eq!(plan.decisions[0].chosen_clef, ClefKind::Treble);
    assert!(!plan.switches.is_empty());
    assert!(matches!(
        plan.decisions[2].chosen_clef,
        ClefKind::Bass | ClefKind::Bass8vb
    ));
    Ok(())
}

#[test]
fn strict_hysteresis_blocks_small_savings() -> Result<(), SpecError> {
    let mut policy = ClefSwitchPolicy::default_orchestral();
    policy.switch_hysteresis_cost = 500;
    policy.hard_override_ledger_lines = None;

    let windows = vec![ScoreWindow {
        measure_index: 1,
        pitches: vec![
            SpelledPitch::new(NoteLetter::C, 0, 4)?,
            SpelledPitch::new(NoteLetter::B, 0, 3)?,
        ],
    }];

    let plan = recommend_clef_switches(&windows, ClefKind::Treble, &policy)?;
    assert!(plan.switches.is_empty());
    assert_eq!(plan.decisions[0].chosen_clef, ClefKind::Treble);
    assert_eq!(plan.suppressed_switch_count, 1);
    Ok(())
}

#[test]
fn integrated_convert_part_and_plan_clefs() -> Result<(), SpecError> {
    let policy = ClefSwitchPolicy::default_orchestral();
    let concert_key = KeySignature::new(-2)?;
    let source_windows = vec![ScoreWindow {
        measure_index: 1,
        pitches: vec![
            SpelledPitch::new(NoteLetter::B, -1, 3)?,
            SpelledPitch::new(NoteLetter::D, 0, 4)?,
            SpelledPitch::new(NoteLetter::F, 0, 4)?,
        ],
    }];

    let plan = convert_part_and_plan_clefs(
        TransposingInstrument::BbClarinet,
        PitchMode::Concert,
        PitchMode::Written,
        concert_key,
        &source_windows,
        ClefKind::Treble,
        &policy,
    )?;

    assert_eq!(plan.converted_key.fifths(), 0);
    assert_eq!(
        plan.converted_windows[0].pitches[0],
        SpelledPitch::new(NoteLetter::C, 0, 4)?
    );
    assert_eq!(plan.clef_plan.decisions.len(), 1);
    Ok(())
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let err_alter = SpelledPitch::new(NoteLetter::C, 3, 4);
    assert!(err_alter.is_err());
    if let Err(err) = err_alter {
        assert!(err.to_string().contains("变音记号"));
    }

    let err_key = KeySignature::new(9);
    assert!(err_key.is_err());
    if let Err(err) = err_key {
        assert!(err.to_string().contains("调号"));
    }

    let mut policy = ClefSwitchPolicy::default_orchestral();
    policy.allowed_clefs.clear();
    let err_policy = recommend_clef_switches(&[], ClefKind::Treble, &policy);
    assert!(err_policy.is_err());
    if let Err(err) = err_policy {
        assert!(err.to_string().contains("允许的谱号"));
    }
}

#[test]
fn custom_transposition_offset_matches_fifths_delta() -> Result<(), SpecError> {
    let offset_bb = TranspositionOffset::new(-1, -2)?;
    assert_eq!(offset_bb.concert_minus_written_fifths(), -2);
    let offset_f = TranspositionOffset::new(-4, -7)?;
    assert_eq!(offset_f.concert_minus_written_fifths(), -1);
    let offset_a = TranspositionOffset::new(-2, -3)?;
    assert_eq!(offset_a.concert_minus_written_fifths(), 3);
    let offset_g = TranspositionOffset::new(-3, -5)?;
    assert_eq!(offset_g.concert_minus_written_fifths(), 1);
    Ok(())
}
