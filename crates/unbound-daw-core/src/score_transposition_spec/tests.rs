use super::{
    ClefKind, ClefSwitchPolicy, DiatonicLetter, InstrumentTranspositionPreset, KeyMode,
    KeySignature, KeyTranspositionPolicy, PartTranspositionRequest, SpelledPitch,
    TranspositionInstrumentProfile, TranspositionSpecError, build_transposition_conversion_plan,
    convert_key_signature, convert_midi_sounding_to_written, convert_midi_written_to_sounding,
    convert_sounding_to_written_pitch, convert_written_to_sounding_pitch, plan_clef_switches,
    recommend_clef_for_pitches,
};

fn must_ok<T, E: std::fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期成功，实际失败：{err:?}");
            loop {}
        }
    }
}

#[test]
fn concert_and_transposing_midi_roundtrip() {
    let presets = [
        InstrumentTranspositionPreset::ConcertC,
        InstrumentTranspositionPreset::PiccoloC,
        InstrumentTranspositionPreset::ClarinetBb,
        InstrumentTranspositionPreset::TrumpetBb,
        InstrumentTranspositionPreset::TenorSaxBb,
        InstrumentTranspositionPreset::BassClarinetBbTreble,
        InstrumentTranspositionPreset::ClarinetA,
        InstrumentTranspositionPreset::AltoSaxEb,
        InstrumentTranspositionPreset::BaritoneSaxEb,
        InstrumentTranspositionPreset::HornF,
        InstrumentTranspositionPreset::EnglishHornF,
        InstrumentTranspositionPreset::AltoFluteG,
        InstrumentTranspositionPreset::GuitarC,
        InstrumentTranspositionPreset::DoubleBassC,
        InstrumentTranspositionPreset::ContrabassoonC,
    ];
    for preset in presets {
        let profile = TranspositionInstrumentProfile::for_preset(preset);
        let written = must_ok(convert_midi_sounding_to_written(60, &profile));
        let sounding = must_ok(convert_midi_written_to_sounding(written, &profile));
        assert_eq!(sounding, 60);
    }
}

#[test]
fn midi_out_of_range_returns_chinese_error() {
    let bb = TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ClarinetBb);
    let err = convert_midi_sounding_to_written(127, &bb);
    assert!(matches!(
        err,
        Err(TranspositionSpecError::TransposedPitchOutOfRange {
            source: 127,
            delta: 2
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("移调后音高超出 MIDI 范围"));
    }

    let invalid = convert_midi_sounding_to_written(128, &bb);
    assert!(matches!(
        invalid,
        Err(TranspositionSpecError::InvalidMidiPitch(128))
    ));
}

#[test]
fn key_signature_conversion_and_enharmonic_simplification() {
    let c_major = must_ok(KeySignature::new(0, KeyMode::Major));
    let bb = TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ClarinetBb);
    let res_bb = must_ok(convert_key_signature(
        c_major,
        &bb,
        KeyTranspositionPolicy::PreferFewerAccidentals,
    ));
    assert_eq!(res_bb.written_key.fifths, 2);
    assert_eq!(res_bb.written_key.canonical_display_zh(), "D 大调");
    assert!(!res_bb.enharmonic_simplified);

    let b_major = must_ok(KeySignature::new(5, KeyMode::Major));
    let res_simp = must_ok(convert_key_signature(
        b_major,
        &bb,
        KeyTranspositionPolicy::PreferFewerAccidentals,
    ));
    assert_eq!(res_simp.raw_fifths_before_wrap, 7);
    assert_eq!(res_simp.written_key.fifths, -5);
    assert_eq!(res_simp.written_key.canonical_display_zh(), "降D 大调");
    assert!(res_simp.enharmonic_simplified);

    let res_strict = must_ok(convert_key_signature(
        b_major,
        &bb,
        KeyTranspositionPolicy::StrictCircleOfFifths,
    ));
    assert_eq!(res_strict.written_key.fifths, 7);
    assert_eq!(res_strict.written_key.canonical_display_zh(), "升C 大调");

    let clarinet_a =
        TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ClarinetA);
    let res_a = must_ok(convert_key_signature(
        c_major,
        &clarinet_a,
        KeyTranspositionPolicy::PreferFewerAccidentals,
    ));
    assert_eq!(res_a.written_key.fifths, -3);
    assert_eq!(res_a.written_key.canonical_display_zh(), "降E 大调");

    let horn = TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::HornF);
    let res_keyless = must_ok(convert_key_signature(
        b_major,
        &horn,
        KeyTranspositionPolicy::KeylessAccidentalMode,
    ));
    assert!(res_keyless.used_keyless_mode);
    assert_eq!(res_keyless.written_key.fifths, 0);
}

#[test]
fn force_sharps_and_force_flats_policies() {
    let f_sharp_major = must_ok(KeySignature::new(6, KeyMode::Major));
    let concert =
        TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ConcertC);
    let flats = must_ok(convert_key_signature(
        f_sharp_major,
        &concert,
        KeyTranspositionPolicy::ForceFlats,
    ));
    assert_eq!(flats.written_key.fifths, -6);
    assert!(flats.enharmonic_simplified);

    let sharps = must_ok(convert_key_signature(
        flats.written_key,
        &concert,
        KeyTranspositionPolicy::ForceSharps,
    ));
    assert_eq!(sharps.written_key.fifths, 6);
    assert!(sharps.enharmonic_simplified);
}

#[test]
fn spelled_pitch_interval_transposition_and_roundtrip() {
    let eb_sax =
        TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::AltoSaxEb);
    let c_major = must_ok(KeySignature::new(0, KeyMode::Major));
    let a_major = must_ok(KeySignature::new(3, KeyMode::Major));
    let sounding = must_ok(SpelledPitch::new(DiatonicLetter::C, 0, 4));
    let written = must_ok(convert_sounding_to_written_pitch(
        sounding, &eb_sax, a_major,
    ));
    assert_eq!(written.letter, DiatonicLetter::A);
    assert_eq!(written.alter, 0);
    assert_eq!(written.octave, 4);

    let back = must_ok(convert_written_to_sounding_pitch(written, &eb_sax, c_major));
    assert_eq!(back, sounding);

    let horn = TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::HornF);
    let f_major = must_ok(KeySignature::new(-1, KeyMode::Major));
    let g_major = must_ok(KeySignature::new(1, KeyMode::Major));
    let bb4 = must_ok(SpelledPitch::new(DiatonicLetter::B, -1, 4));
    let horn_written = must_ok(convert_sounding_to_written_pitch(bb4, &horn, g_major));
    assert_eq!(horn_written.letter, DiatonicLetter::F);
    assert_eq!(horn_written.alter, 0);
    assert_eq!(horn_written.octave, 5);
    let horn_back = must_ok(convert_written_to_sounding_pitch(
        horn_written,
        &horn,
        f_major,
    ));
    assert_eq!(horn_back, bb4);
}

#[test]
fn key_signature_alter_lookup_and_ledger_counts() {
    let d_major = must_ok(KeySignature::new(2, KeyMode::Major));
    assert_eq!(d_major.key_signature_alter_for_letter(DiatonicLetter::F), 1);
    assert_eq!(d_major.key_signature_alter_for_letter(DiatonicLetter::C), 1);
    assert_eq!(d_major.key_signature_alter_for_letter(DiatonicLetter::G), 0);

    let eb_major = must_ok(KeySignature::new(-3, KeyMode::Major));
    assert_eq!(
        eb_major.key_signature_alter_for_letter(DiatonicLetter::B),
        -1
    );
    assert_eq!(
        eb_major.key_signature_alter_for_letter(DiatonicLetter::E),
        -1
    );
    assert_eq!(
        eb_major.key_signature_alter_for_letter(DiatonicLetter::A),
        -1
    );
    assert_eq!(
        eb_major.key_signature_alter_for_letter(DiatonicLetter::D),
        0
    );

    let c4 = must_ok(SpelledPitch::new(DiatonicLetter::C, 0, 4));
    assert_eq!(ClefKind::Treble.ledger_line_count(c4), Some(1));
    assert_eq!(ClefKind::Alto.ledger_line_count(c4), Some(0));
    assert_eq!(ClefKind::Bass.ledger_line_count(c4), Some(1));
    assert_eq!(ClefKind::Percussion.ledger_line_count(c4), None);
}

#[test]
fn smart_clef_recommendation_and_bar_switches() {
    let concert =
        TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ConcertC);
    let low_pitches = vec![
        must_ok(SpelledPitch::new(DiatonicLetter::C, 0, 3)),
        must_ok(SpelledPitch::new(DiatonicLetter::E, 0, 3)),
        must_ok(SpelledPitch::new(DiatonicLetter::G, 0, 3)),
    ];
    let rec = must_ok(recommend_clef_for_pitches(
        &low_pitches,
        &concert,
        ClefSwitchPolicy::SmartMinimizeLedgerLines {
            max_mean_ledger_lines: 1.5,
            hysteresis_ledger_delta: 1.0,
        },
    ));
    assert_eq!(rec.recommended_clef, ClefKind::Bass);
    assert!(rec.switched_from_default);

    let high_pitches = vec![
        must_ok(SpelledPitch::new(DiatonicLetter::G, 0, 5)),
        must_ok(SpelledPitch::new(DiatonicLetter::A, 0, 5)),
    ];
    let bars = vec![
        (0, high_pitches.clone()),
        (1, low_pitches),
        (2, high_pitches),
    ];
    let switches = must_ok(plan_clef_switches(
        &bars,
        &concert,
        ClefSwitchPolicy::SmartMinimizeLedgerLines {
            max_mean_ledger_lines: 1.5,
            hysteresis_ledger_delta: 1.0,
        },
    ));
    assert_eq!(switches.len(), 2);
    assert_eq!(switches[0].bar_index, 1);
    assert_eq!(switches[0].to_clef, ClefKind::Bass);
    assert_eq!(switches[1].bar_index, 2);
    assert_eq!(switches[1].to_clef, ClefKind::Treble);
}

#[test]
fn batch_plan_validates_parts_and_converts_successfully() {
    let c_major = must_ok(KeySignature::new(0, KeyMode::Major));
    let empty_err = build_transposition_conversion_plan(
        c_major,
        &[],
        KeyTranspositionPolicy::PreferFewerAccidentals,
        ClefSwitchPolicy::KeepDefault,
    );
    assert!(matches!(
        empty_err,
        Err(TranspositionSpecError::EmptyScorePartList)
    ));

    let dup_req = PartTranspositionRequest {
        part_id: String::from("p1"),
        profile: TranspositionInstrumentProfile::for_preset(
            InstrumentTranspositionPreset::ClarinetBb,
        ),
        bar_sounding_pitches: vec![(0, vec![must_ok(SpelledPitch::new(DiatonicLetter::C, 0, 4))])],
    };
    let dup_err = build_transposition_conversion_plan(
        c_major,
        &[dup_req.clone(), dup_req],
        KeyTranspositionPolicy::PreferFewerAccidentals,
        ClefSwitchPolicy::KeepDefault,
    );
    assert!(matches!(
        dup_err,
        Err(TranspositionSpecError::DuplicatePartId(id)) if id == "p1"
    ));

    let reqs = vec![
        PartTranspositionRequest {
            part_id: String::from("cl_bb"),
            profile: TranspositionInstrumentProfile::for_preset(
                InstrumentTranspositionPreset::ClarinetBb,
            ),
            bar_sounding_pitches: vec![(
                0,
                vec![must_ok(SpelledPitch::new(DiatonicLetter::C, 0, 4))],
            )],
        },
        PartTranspositionRequest {
            part_id: String::from("hn_f"),
            profile: TranspositionInstrumentProfile::for_preset(
                InstrumentTranspositionPreset::HornF,
            ),
            bar_sounding_pitches: vec![(
                0,
                vec![must_ok(SpelledPitch::new(DiatonicLetter::F, 0, 3))],
            )],
        },
    ];
    let plan = must_ok(build_transposition_conversion_plan(
        c_major,
        &reqs,
        KeyTranspositionPolicy::PreferFewerAccidentals,
        ClefSwitchPolicy::SmartMinimizeLedgerLines {
            max_mean_ledger_lines: 1.5,
            hysteresis_ledger_delta: 0.8,
        },
    ));
    assert_eq!(plan.parts.len(), 2);
    assert_eq!(plan.parts[0].key_conversion.written_key.fifths, 2);
    assert_eq!(plan.parts[1].key_conversion.written_key.fifths, 1);
    assert_eq!(plan.parts[0].written_bars[0].1[0].letter, DiatonicLetter::D);
    assert_eq!(plan.parts[1].written_bars[0].1[0].letter, DiatonicLetter::C);
}

#[test]
fn custom_profile_and_error_messages_are_chinese() {
    let err = TranspositionInstrumentProfile::custom(
        "超界乐器",
        60,
        0,
        0,
        ClefKind::Treble,
        true,
        Vec::new(),
    );
    assert!(matches!(
        err,
        Err(TranspositionSpecError::InvalidCustomInterval { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("自定义移调乐器规格无效"));
    }

    let empty_clef = recommend_clef_for_pitches(
        &[],
        &TranspositionInstrumentProfile::for_preset(InstrumentTranspositionPreset::ConcertC),
        ClefSwitchPolicy::KeepDefault,
    );
    assert!(matches!(
        empty_clef,
        Err(TranspositionSpecError::EmptyPitchSequence)
    ));
}
