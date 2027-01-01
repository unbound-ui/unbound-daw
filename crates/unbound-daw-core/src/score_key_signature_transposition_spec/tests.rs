use super::{
    Accidental, AccidentalDisplayReason, BarAccidentalState, EnharmonicPolicy, KeyMode,
    KeySignature, KeySignatureTranspositionError, NaturalLetter, SpelledPitch,
    TransposingInstrument, audit_key_change, compute_cautionary_naturals,
    enumerate_enharmonic_spellings, normalize_enharmonic_spelling,
};

#[test]
fn circle_of_fifths_validation_and_mapping() -> Result<(), KeySignatureTranspositionError> {
    assert!(KeySignature::new(-8, KeyMode::Major).is_err());
    assert!(KeySignature::new(8, KeyMode::Minor).is_err());

    let err = KeySignature::new(9, KeyMode::Major);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("五度圈升降号计数超出合法范围"));
    }

    let c_maj = KeySignature::new(0, KeyMode::Major)?;
    assert!(c_maj.is_natural_key());
    assert_eq!(c_maj.accidental_count(), 0);
    assert!(c_maj.affected_letters().is_empty());
    assert_eq!(c_maj.tonic_pitch_class(), 0);
    assert_eq!(c_maj.chinese_label(), "C 大调");

    let e_maj = KeySignature::new(4, KeyMode::Major)?;
    assert!(e_maj.is_sharp_key());
    assert_eq!(
        e_maj.affected_letters(),
        vec![
            NaturalLetter::F,
            NaturalLetter::C,
            NaturalLetter::G,
            NaturalLetter::D
        ]
    );
    assert_eq!(
        e_maj.signature_accidental_for(NaturalLetter::F),
        Accidental::Sharp
    );
    assert_eq!(
        e_maj.signature_accidental_for(NaturalLetter::A),
        Accidental::Natural
    );

    let eb_maj = KeySignature::new(-3, KeyMode::Major)?;
    assert!(eb_maj.is_flat_key());
    assert_eq!(
        eb_maj.affected_letters(),
        vec![NaturalLetter::B, NaturalLetter::E, NaturalLetter::A]
    );
    assert_eq!(
        eb_maj.signature_accidental_for(NaturalLetter::B),
        Accidental::Flat
    );
    assert_eq!(eb_maj.chinese_label(), "Eb 大调");

    let rel_minor = eb_maj.relative_key();
    assert_eq!(rel_minor.mode(), KeyMode::Minor);
    assert_eq!(rel_minor.fifths(), -3);
    assert_eq!(rel_minor.tonic_pitch_class(), 0);
    assert_eq!(rel_minor.chinese_label(), "C 小调");

    let par_major = rel_minor.parallel_key()?;
    assert_eq!(par_major.fifths(), 0);
    assert_eq!(par_major.mode(), KeyMode::Major);

    let cb_maj = KeySignature::new(-7, KeyMode::Major)?;
    assert!(cb_maj.parallel_key().is_err());
    if let Err(e) = cb_maj.parallel_key() {
        assert!(e.to_string().contains("同名大小调"));
    }

    let f_sharp_maj = KeySignature::new(6, KeyMode::Major)?;
    let gb_maj = f_sharp_maj.enharmonic_equivalent();
    assert_eq!(gb_maj, Some(KeySignature::new(-6, KeyMode::Major)?));
    assert_eq!(c_maj.enharmonic_equivalent(), None);

    let transposed = c_maj.transpose_by_semitones(1, true);
    assert_eq!(transposed.fifths(), -5);
    assert_eq!(transposed.chinese_label(), "Db 大调");
    let transposed_sharp = c_maj.transpose_by_semitones(1, false);
    assert_eq!(transposed_sharp.fifths(), 7);
    assert_eq!(transposed_sharp.chinese_label(), "C# 大调");

    Ok(())
}

#[test]
fn transposing_instruments_roundtrip_all_five() -> Result<(), KeySignatureTranspositionError> {
    let written_c4 = SpelledPitch::new(NaturalLetter::C, Accidental::Natural, 4);

    let cases = [
        (
            TransposingInstrument::C,
            NaturalLetter::C,
            Accidental::Natural,
            4,
            "C 调乐器",
        ),
        (
            TransposingInstrument::Bb,
            NaturalLetter::B,
            Accidental::Flat,
            3,
            "Bb 调乐器",
        ),
        (
            TransposingInstrument::Eb,
            NaturalLetter::E,
            Accidental::Flat,
            3,
            "Eb 调乐器",
        ),
        (
            TransposingInstrument::F,
            NaturalLetter::F,
            Accidental::Natural,
            3,
            "F 调乐器",
        ),
        (
            TransposingInstrument::A,
            NaturalLetter::A,
            Accidental::Natural,
            3,
            "A 调乐器",
        ),
    ];

    let concert_c = KeySignature::new(0, KeyMode::Major)?;
    for (inst, expected_letter, expected_acc, expected_oct, expected_name) in cases {
        assert_eq!(inst.chinese_name(), expected_name);
        let concert = inst.written_to_concert_pitch(written_c4)?;
        assert_eq!(concert.letter, expected_letter);
        assert_eq!(concert.accidental, expected_acc);
        assert_eq!(concert.octave, expected_oct);

        let back = inst.concert_to_written_pitch(concert)?;
        assert_eq!(back, written_c4);

        let written_key = inst.concert_to_written_key(concert_c);
        let concert_back = inst.written_to_concert_key(written_key);
        assert_eq!(
            concert_back.tonic_pitch_class(),
            concert_c.tonic_pitch_class()
        );
    }

    let bb = TransposingInstrument::Bb;
    let concert_bb = KeySignature::new(-2, KeyMode::Major)?;
    assert_eq!(bb.concert_to_written_key(concert_bb).fifths(), 0);
    let concert_b = KeySignature::new(5, KeyMode::Major)?;
    let eb = TransposingInstrument::Eb;
    assert_eq!(eb.concert_to_written_key(concert_b).fifths(), -4);

    Ok(())
}

#[test]
fn enharmonic_spelling_enumeration_and_normalization() -> Result<(), KeySignatureTranspositionError>
{
    assert!(enumerate_enharmonic_spellings(128).is_err());

    let c4_spellings = enumerate_enharmonic_spellings(60)?;
    assert!(c4_spellings.contains(&SpelledPitch::new(NaturalLetter::C, Accidental::Natural, 4)));
    assert!(c4_spellings.contains(&SpelledPitch::new(NaturalLetter::B, Accidental::Sharp, 3)));
    assert!(c4_spellings.contains(&SpelledPitch::new(
        NaturalLetter::D,
        Accidental::DoubleFlat,
        4
    )));

    let d_maj = KeySignature::new(2, KeyMode::Major)?;
    let gb4 = SpelledPitch::new(NaturalLetter::G, Accidental::Flat, 4);
    let norm_in_d =
        normalize_enharmonic_spelling(gb4, d_maj, EnharmonicPolicy::PreferKeySignature)?;
    assert_eq!(
        norm_in_d,
        SpelledPitch::new(NaturalLetter::F, Accidental::Sharp, 4)
    );
    assert_eq!(norm_in_d.display_name(), "F#4");

    let ab_maj = KeySignature::new(-4, KeyMode::Major)?;
    let g_sharp4 = SpelledPitch::new(NaturalLetter::G, Accidental::Sharp, 4);
    let norm_in_ab =
        normalize_enharmonic_spelling(g_sharp4, ab_maj, EnharmonicPolicy::PreferKeySignature)?;
    assert_eq!(
        norm_in_ab,
        SpelledPitch::new(NaturalLetter::A, Accidental::Flat, 4)
    );

    let c_maj = KeySignature::new(0, KeyMode::Major)?;
    let sharp_pref = normalize_enharmonic_spelling(gb4, c_maj, EnharmonicPolicy::PreferSharps)?;
    assert_eq!(sharp_pref.accidental, Accidental::Sharp);

    let flat_pref = normalize_enharmonic_spelling(g_sharp4, c_maj, EnharmonicPolicy::PreferFlats)?;
    assert_eq!(flat_pref.accidental, Accidental::Flat);

    let b_sharp3 = SpelledPitch::new(NaturalLetter::B, Accidental::Sharp, 3);
    let nat_pref = normalize_enharmonic_spelling(b_sharp3, c_maj, EnharmonicPolicy::PreferNatural)?;
    assert_eq!(
        nat_pref,
        SpelledPitch::new(NaturalLetter::C, Accidental::Natural, 4)
    );

    Ok(())
}

#[test]
fn cross_bar_accidental_scoping_and_ties() {
    let g_maj = match KeySignature::new(1, KeyMode::Major) {
        Ok(k) => k,
        Err(_) => return,
    };
    let mut state = BarAccidentalState::new(g_maj);
    assert_eq!(state.active_key(), g_maj);

    let f_sharp4 = SpelledPitch::new(NaturalLetter::F, Accidental::Sharp, 4);
    let first = state.process_note(f_sharp4, false, false);
    assert_eq!(first.displayed, None);
    assert_eq!(first.reason, AccidentalDisplayReason::NoneNeeded);

    let f_nat4 = SpelledPitch::new(NaturalLetter::F, Accidental::Natural, 4);
    let natural_override = state.process_note(f_nat4, false, false);
    assert_eq!(natural_override.displayed, Some(Accidental::Natural));
    assert_eq!(
        natural_override.reason,
        AccidentalDisplayReason::NewMeasureAccidental
    );
    assert_eq!(
        state.effective_accidental(4, NaturalLetter::F),
        Accidental::Natural
    );
    assert_eq!(
        state.active_overrides(),
        vec![(NaturalLetter::F, Accidental::Natural)]
    );

    let repeat_nat = state.process_note(f_nat4, false, false);
    assert_eq!(repeat_nat.displayed, None);
    assert_eq!(repeat_nat.reason, AccidentalDisplayReason::NoneNeeded);

    let back_to_sharp = state.process_note(f_sharp4, false, false);
    assert_eq!(back_to_sharp.displayed, Some(Accidental::Sharp));
    assert_eq!(
        back_to_sharp.reason,
        AccidentalDisplayReason::CancelsToKeySignature
    );

    let f_double_sharp4 = SpelledPitch::new(NaturalLetter::F, Accidental::DoubleSharp, 4);
    let override_again = state.process_note(f_double_sharp4, false, false);
    assert_eq!(override_again.displayed, Some(Accidental::DoubleSharp));
    assert_eq!(
        override_again.reason,
        AccidentalDisplayReason::OverridesActiveState
    );

    state.begin_measure(g_maj);
    let tied_note = state.process_note(f_double_sharp4, true, false);
    assert_eq!(tied_note.displayed, None);
    assert_eq!(
        tied_note.reason,
        AccidentalDisplayReason::TiedCarryoverSuppressed
    );

    state.begin_measure(g_maj);
    let new_bar_f_sharp = state.process_note(f_sharp4, false, false);
    assert_eq!(new_bar_f_sharp.displayed, Some(Accidental::Sharp));
    assert_eq!(
        new_bar_f_sharp.reason,
        AccidentalDisplayReason::CancelsToKeySignature
    );
    assert!(new_bar_f_sharp.is_cautionary);

    let forced = state.process_note(f_sharp4, false, true);
    assert_eq!(forced.displayed, Some(Accidental::Sharp));
    assert_eq!(forced.reason, AccidentalDisplayReason::ForcedCautionary);
    assert!(forced.is_cautionary);
}

#[test]
fn key_change_cautionary_audit() -> Result<(), KeySignatureTranspositionError> {
    let d_maj = KeySignature::new(2, KeyMode::Major)?;
    let f_maj = KeySignature::new(-1, KeyMode::Major)?;

    let naturals = compute_cautionary_naturals(d_maj, f_maj);
    assert_eq!(naturals, vec![NaturalLetter::F, NaturalLetter::C]);

    let next_pitches = [
        SpelledPitch::new(NaturalLetter::F, Accidental::Natural, 4),
        SpelledPitch::new(NaturalLetter::C, Accidental::Natural, 5),
        SpelledPitch::new(NaturalLetter::B, Accidental::Flat, 4),
        SpelledPitch::new(NaturalLetter::G, Accidental::Natural, 4),
    ];
    let overrides = [(NaturalLetter::G, Accidental::Sharp)];
    let report = audit_key_change(12, d_maj, f_maj, &overrides, &next_pitches);

    assert_eq!(report.measure_index, 12);
    assert_eq!(report.old_key, d_maj);
    assert_eq!(report.new_key, f_maj);
    assert!(report.requires_double_barline);
    assert_eq!(
        report.cancelled_letters,
        vec![NaturalLetter::F, NaturalLetter::C]
    );
    assert!(report.switched_direction_letters.is_empty());
    assert_eq!(report.cautionary_recommendations.len(), 4);
    assert!(
        report.cautionary_recommendations[3]
            .reason
            .contains("取消上一小节临时变音记号")
    );

    let b_maj = KeySignature::new(5, KeyMode::Major)?;
    let cb_maj = KeySignature::new(-7, KeyMode::Major)?;
    let switch_report = audit_key_change(24, b_maj, cb_maj, &[], &[]);
    assert!(!switch_report.switched_direction_letters.is_empty());

    let same_report = audit_key_change(30, f_maj, f_maj, &[], &[]);
    assert!(!same_report.requires_double_barline);

    Ok(())
}

#[test]
fn error_messages_are_chinese_and_midi_bounds_checked() -> Result<(), KeySignatureTranspositionError>
{
    let high = SpelledPitch::new(NaturalLetter::G, Accidental::Natural, 9);
    assert_eq!(high.midi_note()?, 127);
    let too_high = high.transpose_diatonic(1, 0);
    assert!(too_high.is_err());
    if let Err(e) = too_high {
        assert!(e.to_string().contains("超出合法范围"));
    }

    let c4 = SpelledPitch::new(NaturalLetter::C, Accidental::Natural, 4);
    let bad_acc = c4.transpose_diatonic(4, 0);
    assert!(bad_acc.is_err());
    if let Err(e) = bad_acc {
        assert!(e.to_string().contains("变音偏移量超出支持范围"));
    }

    Ok(())
}
