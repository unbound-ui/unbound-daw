use super::{
    Accidental, AccidentalDisplayMode, AccidentalGlyph, AccidentalReason, CourtesyAccidentalPolicy,
    DiatonicLetter, KeyMode, KeySignature, MeasureKeyChange, MelodicDirection, NotationRuleStyle,
    NoteEventInput, PitchSpelling, ScoreAccidentalResolver, ScoreRuleError, SpellingContext,
    enumerate_enharmonic_spellings, plan_key_signature_change, spell_midi_pitch,
    spell_midi_sequence,
};

fn key(fifths: i8, mode: KeyMode) -> Result<KeySignature, ScoreRuleError> {
    KeySignature::new(fifths, mode)
}

fn note(
    event_id: u64,
    measure_index: u32,
    tick_in_measure: u32,
    letter: DiatonicLetter,
    accidental: Accidental,
    octave: i8,
) -> NoteEventInput {
    NoteEventInput {
        event_id,
        measure_index,
        tick_in_measure,
        voice: 0,
        spelling: PitchSpelling::new(letter, accidental, octave),
        is_tied_from_previous: false,
        ties_to_next: false,
        starts_new_system: false,
    }
}

#[test]
fn circle_of_fifths_all_thirty_keys_and_tables() -> Result<(), ScoreRuleError> {
    let majors = KeySignature::all_major_keys();
    let minors = KeySignature::all_minor_keys();
    let all = KeySignature::all_thirty_keys();
    assert_eq!(majors.len(), 15);
    assert_eq!(minors.len(), 15);
    assert_eq!(all.len(), 30);

    let c_major = key(0, KeyMode::Major)?;
    assert_eq!(c_major.tonic(), (DiatonicLetter::C, Accidental::Natural));
    assert_eq!(c_major.display_name_zh(), "C 大调");
    assert_eq!(c_major.relative_key(), key(0, KeyMode::Minor)?);
    assert_eq!(c_major.parallel_key()?, key(-3, KeyMode::Minor)?);
    assert!(c_major.ordered_signature_accidentals().is_empty());

    let c_sharp_major = key(7, KeyMode::Major)?;
    assert_eq!(
        c_sharp_major.tonic(),
        (DiatonicLetter::C, Accidental::Sharp)
    );
    assert_eq!(c_sharp_major.display_name_zh(), "C♯ 大调");
    assert_eq!(c_sharp_major.ordered_signature_accidentals().len(), 7);
    let sharp_map = c_sharp_major.accidental_map();
    for letter in DiatonicLetter::all() {
        assert_eq!(sharp_map.get(&letter), Some(&Accidental::Sharp));
    }

    let c_flat_major = key(-7, KeyMode::Major)?;
    assert_eq!(c_flat_major.tonic(), (DiatonicLetter::C, Accidental::Flat));
    assert_eq!(c_flat_major.display_name_zh(), "C♭ 大调");
    assert_eq!(c_flat_major.ordered_signature_accidentals().len(), 7);
    assert_eq!(
        c_flat_major.parallel_key(),
        Err(ScoreRuleError::ParallelKeyOutOfRange {
            from_fifths: -7,
            target_fifths: -10,
        })
    );

    let a_minor = key(0, KeyMode::Minor)?;
    assert_eq!(a_minor.tonic(), (DiatonicLetter::A, Accidental::Natural));
    assert_eq!(a_minor.mode(), KeyMode::Minor);
    assert_eq!(a_minor.parallel_key()?, key(3, KeyMode::Major)?);
    assert_eq!(
        a_minor.harmonic_minor_leading_tone(),
        Some((DiatonicLetter::G, Accidental::Sharp))
    );

    let g_sharp_minor = key(5, KeyMode::Minor)?;
    assert_eq!(
        g_sharp_minor.harmonic_minor_leading_tone(),
        Some((DiatonicLetter::F, Accidental::DoubleSharp))
    );

    assert_eq!(
        KeySignature::new(8, KeyMode::Major),
        Err(ScoreRuleError::InvalidFifths(8))
    );
    assert_eq!(
        KeySignature::new(-8, KeyMode::Minor),
        Err(ScoreRuleError::InvalidFifths(-8))
    );
    Ok(())
}

#[test]
fn key_signature_change_modern_vs_traditional_cancellations() -> Result<(), ScoreRuleError> {
    let e_major = key(4, KeyMode::Major)?;
    let e_flat_major = key(-3, KeyMode::Major)?;
    let d_major = key(2, KeyMode::Major)?;
    let c_major = key(0, KeyMode::Major)?;

    let trad_cross =
        plan_key_signature_change(e_major, e_flat_major, NotationRuleStyle::Traditional);
    assert_eq!(trad_cross.cancellations.len(), 4);
    assert_eq!(trad_cross.cancellations[0].letter, DiatonicLetter::F);
    assert_eq!(
        trad_cross.cancellations[0].previous_accidental,
        Accidental::Sharp
    );
    assert_eq!(
        trad_cross.cancellations[0].cancellation_glyph,
        AccidentalGlyph::Natural
    );
    assert_eq!(trad_cross.cancellations[0].order_index, 0);
    assert_eq!(trad_cross.new_signature_accidentals.len(), 3);
    assert!(trad_cross.diagnostic_zh.contains("传统记谱规范"));

    let modern_cross = plan_key_signature_change(e_major, e_flat_major, NotationRuleStyle::Modern);
    assert!(modern_cross.cancellations.is_empty());
    assert_eq!(modern_cross.new_signature_accidentals.len(), 3);
    assert!(modern_cross.diagnostic_zh.contains("现代记谱规范"));

    let modern_reduce = plan_key_signature_change(e_major, d_major, NotationRuleStyle::Modern);
    assert_eq!(modern_reduce.cancellations.len(), 2);
    assert_eq!(modern_reduce.cancellations[0].letter, DiatonicLetter::G);
    assert_eq!(modern_reduce.cancellations[1].letter, DiatonicLetter::D);

    let modern_to_c = plan_key_signature_change(e_major, c_major, NotationRuleStyle::Modern);
    assert_eq!(modern_to_c.cancellations.len(), 4);
    assert!(modern_to_c.new_signature_accidentals.is_empty());

    let same_key =
        plan_key_signature_change(c_major, key(0, KeyMode::Minor)?, NotationRuleStyle::Modern);
    assert!(same_key.cancellations.is_empty());
    assert!(same_key.diagnostic_zh.contains("无需还原记号"));
    Ok(())
}

#[test]
fn intra_measure_same_octave_inheritance_and_cross_measure_courtesy() -> Result<(), ScoreRuleError>
{
    let c_major = key(0, KeyMode::Major)?;
    let resolver = ScoreAccidentalResolver::new(c_major, CourtesyAccidentalPolicy::modern());
    let events = vec![
        note(1, 0, 0, DiatonicLetter::F, Accidental::Sharp, 4),
        note(2, 0, 480, DiatonicLetter::F, Accidental::Sharp, 4),
        note(3, 0, 960, DiatonicLetter::F, Accidental::Natural, 5),
        note(4, 1, 0, DiatonicLetter::F, Accidental::Natural, 4),
        note(5, 1, 480, DiatonicLetter::F, Accidental::Natural, 4),
    ];

    let res = resolver.resolve(&events, &[])?;
    assert_eq!(res.resolved_notes.len(), 5);
    assert_eq!(res.resolved_notes[0].glyph, AccidentalGlyph::Sharp);
    assert_eq!(
        res.resolved_notes[0].display_mode,
        AccidentalDisplayMode::Standard
    );
    assert_eq!(
        res.resolved_notes[0].reason,
        AccidentalReason::ExplicitAlteration
    );

    assert_eq!(res.resolved_notes[1].glyph, AccidentalGlyph::None);
    assert_eq!(
        res.resolved_notes[1].display_mode,
        AccidentalDisplayMode::Hidden
    );
    assert_eq!(
        res.resolved_notes[1].reason,
        AccidentalReason::MeasureStateInherited
    );

    assert_eq!(res.resolved_notes[2].glyph, AccidentalGlyph::Natural);
    assert_eq!(
        res.resolved_notes[2].display_mode,
        AccidentalDisplayMode::CourtesyParenthesized
    );
    assert_eq!(
        res.resolved_notes[2].reason,
        AccidentalReason::CrossOctaveCourtesy
    );

    assert_eq!(res.resolved_notes[3].glyph, AccidentalGlyph::Natural);
    assert_eq!(
        res.resolved_notes[3].display_mode,
        AccidentalDisplayMode::CourtesyParenthesized
    );
    assert_eq!(
        res.resolved_notes[3].reason,
        AccidentalReason::CrossMeasureCourtesy
    );

    assert_eq!(res.resolved_notes[4].glyph, AccidentalGlyph::None);
    assert_eq!(
        res.resolved_notes[4].reason,
        AccidentalReason::MeasureStateInherited
    );
    assert_eq!(res.explicit_count, 1);
    assert_eq!(res.courtesy_count, 2);
    Ok(())
}

#[test]
fn tie_across_barline_continuation_post_tie_restore_and_rearticulation()
-> Result<(), ScoreRuleError> {
    let c_major = key(0, KeyMode::Major)?;
    let resolver = ScoreAccidentalResolver::new(c_major, CourtesyAccidentalPolicy::modern());

    let mut n1 = note(10, 0, 1440, DiatonicLetter::C, Accidental::Sharp, 4);
    n1.ties_to_next = true;

    let mut n2 = note(11, 1, 0, DiatonicLetter::C, Accidental::Sharp, 4);
    n2.is_tied_from_previous = true;

    let n3 = note(12, 1, 480, DiatonicLetter::C, Accidental::Natural, 4);

    let mut n4 = note(13, 1, 1440, DiatonicLetter::G, Accidental::Sharp, 4);
    n4.ties_to_next = true;

    let mut n5 = note(14, 2, 0, DiatonicLetter::G, Accidental::Sharp, 4);
    n5.is_tied_from_previous = true;

    let n6 = note(15, 2, 480, DiatonicLetter::G, Accidental::Sharp, 4);

    let mut n7 = note(16, 2, 1440, DiatonicLetter::B, Accidental::Flat, 4);
    n7.ties_to_next = true;

    let mut n8 = note(17, 3, 0, DiatonicLetter::B, Accidental::Flat, 4);
    n8.is_tied_from_previous = true;
    n8.starts_new_system = true;

    let res = resolver.resolve(&[n1, n2, n3, n4, n5, n6, n7, n8], &[])?;

    assert_eq!(res.resolved_notes[1].glyph, AccidentalGlyph::None);
    assert_eq!(
        res.resolved_notes[1].reason,
        AccidentalReason::TieContinuationHidden
    );

    assert_eq!(res.resolved_notes[2].glyph, AccidentalGlyph::Natural);
    assert_eq!(
        res.resolved_notes[2].display_mode,
        AccidentalDisplayMode::CourtesyParenthesized
    );
    assert_eq!(
        res.resolved_notes[2].reason,
        AccidentalReason::PostTieRestoredToKey
    );

    assert_eq!(res.resolved_notes[4].glyph, AccidentalGlyph::None);
    assert_eq!(
        res.resolved_notes[4].reason,
        AccidentalReason::TieContinuationHidden
    );

    assert_eq!(res.resolved_notes[5].glyph, AccidentalGlyph::Sharp);
    assert_eq!(
        res.resolved_notes[5].display_mode,
        AccidentalDisplayMode::Standard
    );
    assert_eq!(
        res.resolved_notes[5].reason,
        AccidentalReason::PostTieRearticulatedAltered
    );

    assert_eq!(res.resolved_notes[7].glyph, AccidentalGlyph::Flat);
    assert_eq!(
        res.resolved_notes[7].display_mode,
        AccidentalDisplayMode::CourtesyParenthesized
    );
    assert_eq!(
        res.resolved_notes[7].reason,
        AccidentalReason::TieSystemBreakReminder
    );
    Ok(())
}

#[test]
fn traditional_double_accidental_compound_resolution_and_key_change_courtesy()
-> Result<(), ScoreRuleError> {
    let g_major = key(1, KeyMode::Major)?;
    let mut trad_policy = CourtesyAccidentalPolicy::traditional();
    trad_policy.parenthesize_courtesy = false;
    let trad_resolver = ScoreAccidentalResolver::new(g_major, trad_policy);

    let events = vec![
        note(1, 0, 0, DiatonicLetter::F, Accidental::DoubleSharp, 4),
        note(2, 0, 480, DiatonicLetter::F, Accidental::Sharp, 4),
        note(3, 0, 960, DiatonicLetter::B, Accidental::DoubleFlat, 4),
        note(4, 0, 1440, DiatonicLetter::B, Accidental::Flat, 4),
        note(5, 1, 0, DiatonicLetter::F, Accidental::Natural, 4),
    ];
    let changes = vec![MeasureKeyChange {
        measure_index: 1,
        new_key: key(0, KeyMode::Major)?,
    }];

    let res = trad_resolver.resolve(&events, &changes)?;
    assert_eq!(res.resolved_notes[1].glyph, AccidentalGlyph::NaturalSharp);
    assert_eq!(res.resolved_notes[1].glyph.symbol(), "♮♯");
    assert_eq!(res.resolved_notes[3].glyph, AccidentalGlyph::NaturalFlat);
    assert_eq!(res.resolved_notes[3].glyph.symbol(), "♮♭");
    assert_eq!(res.resolved_notes[4].glyph, AccidentalGlyph::Natural);
    assert_eq!(
        res.resolved_notes[4].display_mode,
        AccidentalDisplayMode::CourtesyPlain
    );
    assert_eq!(
        res.resolved_notes[4].reason,
        AccidentalReason::KeyChangeCourtesy
    );
    assert_eq!(res.key_changes.len(), 1);

    let modern_resolver = ScoreAccidentalResolver::new(g_major, CourtesyAccidentalPolicy::modern());
    let modern_res = modern_resolver.resolve(&events[..2], &[])?;
    assert_eq!(modern_res.resolved_notes[1].glyph, AccidentalGlyph::Sharp);
    assert_eq!(modern_res.resolved_notes[1].glyph.symbol(), "♯");
    Ok(())
}

#[test]
fn midi_enharmonic_spelling_diatonic_melodic_and_harmonic_minor() -> Result<(), ScoreRuleError> {
    let f_sharp_major = key(6, KeyMode::Major)?;
    let ctx_fs = SpellingContext::for_key(f_sharp_major);
    let e_sharp = spell_midi_pitch(65, &ctx_fs)?;
    assert_eq!(
        e_sharp.best.spelling,
        PitchSpelling::new(DiatonicLetter::E, Accidental::Sharp, 4)
    );
    assert!(e_sharp.best.is_diatonic_in_key);
    assert_eq!(e_sharp.best.spelling.to_midi_pitch()?, 65);

    let g_flat_major = key(-6, KeyMode::Major)?;
    let ctx_gb = SpellingContext::for_key(g_flat_major);
    let c_flat = spell_midi_pitch(71, &ctx_gb)?;
    assert_eq!(
        c_flat.best.spelling,
        PitchSpelling::new(DiatonicLetter::C, Accidental::Flat, 5)
    );
    assert_eq!(c_flat.best.spelling.to_midi_pitch()?, 71);

    let c_major = key(0, KeyMode::Major)?;
    let asc_ctx = SpellingContext {
        key_signature: c_major,
        melodic_direction: MelodicDirection::Ascending,
        allow_double_accidentals: false,
        prefer_harmonic_minor_leading_tone: true,
        previous_midi: None,
    };
    let desc_ctx = SpellingContext {
        melodic_direction: MelodicDirection::Descending,
        ..asc_ctx
    };
    assert_eq!(
        spell_midi_pitch(61, &asc_ctx)?.best.spelling,
        PitchSpelling::new(DiatonicLetter::C, Accidental::Sharp, 4)
    );
    assert_eq!(
        spell_midi_pitch(61, &desc_ctx)?.best.spelling,
        PitchSpelling::new(DiatonicLetter::D, Accidental::Flat, 4)
    );

    let a_minor = key(0, KeyMode::Minor)?;
    let g_sharp = spell_midi_pitch(68, &SpellingContext::for_key(a_minor))?;
    assert_eq!(
        g_sharp.best.spelling,
        PitchSpelling::new(DiatonicLetter::G, Accidental::Sharp, 4)
    );
    assert!(g_sharp.best.matches_harmonic_minor_leading_tone);

    let g_sharp_minor = key(5, KeyMode::Minor)?;
    let f_double_sharp_ctx = SpellingContext {
        key_signature: g_sharp_minor,
        melodic_direction: MelodicDirection::Ascending,
        allow_double_accidentals: true,
        prefer_harmonic_minor_leading_tone: true,
        previous_midi: None,
    };
    let f_double_sharp = spell_midi_pitch(67, &f_double_sharp_ctx)?;
    assert_eq!(
        f_double_sharp.best.spelling,
        PitchSpelling::new(DiatonicLetter::F, Accidental::DoubleSharp, 4)
    );
    assert!(f_double_sharp.best.matches_harmonic_minor_leading_tone);

    let seq = spell_midi_sequence(&[60, 61, 62, 61, 60], c_major, false, true)?;
    assert_eq!(seq[1].best.spelling.accidental, Accidental::Sharp);
    assert_eq!(seq[3].best.spelling.accidental, Accidental::Flat);

    let all_c4 = enumerate_enharmonic_spellings(60, true)?;
    assert!(all_c4.contains(&PitchSpelling::new(DiatonicLetter::B, Accidental::Sharp, 3)));
    assert!(all_c4.contains(&PitchSpelling::new(
        DiatonicLetter::C,
        Accidental::Natural,
        4
    )));
    assert!(all_c4.contains(&PitchSpelling::new(
        DiatonicLetter::D,
        Accidental::DoubleFlat,
        4
    )));
    Ok(())
}

#[test]
fn error_paths_and_chinese_diagnostics_coverage() -> Result<(), ScoreRuleError> {
    let err_fifths = KeySignature::new(9, KeyMode::Major);
    assert!(matches!(err_fifths, Err(ScoreRuleError::InvalidFifths(9))));
    if let Err(err) = err_fifths {
        assert!(err.to_string().contains("无效的五度圈升降号数量"));
    }

    let err_midi = enumerate_enharmonic_spellings(128, false);
    assert!(matches!(
        err_midi,
        Err(ScoreRuleError::InvalidMidiPitch(128))
    ));
    if let Err(err) = err_midi {
        assert!(err.to_string().contains("无效的 MIDI 音高值"));
    }

    let oob_pitch = PitchSpelling::new(DiatonicLetter::C, Accidental::Flat, -1).to_midi_pitch();
    assert!(matches!(
        oob_pitch,
        Err(ScoreRuleError::PitchOutOfMidiRange { .. })
    ));
    if let Err(err) = oob_pitch {
        assert!(err.to_string().contains("超出 MIDI 合法范围"));
    }
    assert_eq!(
        PitchSpelling::new(DiatonicLetter::C, Accidental::Natural, 4).staff_step(),
        28
    );

    let c_major = key(0, KeyMode::Major)?;
    let resolver = ScoreAccidentalResolver::new(c_major, CourtesyAccidentalPolicy::modern());

    let dup_err = resolver.resolve(
        &[
            note(7, 0, 0, DiatonicLetter::C, Accidental::Natural, 4),
            note(7, 0, 480, DiatonicLetter::D, Accidental::Natural, 4),
        ],
        &[],
    );
    assert!(matches!(dup_err, Err(ScoreRuleError::DuplicateEventId(7))));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("音符事件编号重复"));
    }

    let conflict_err = resolver.resolve(
        &[],
        &[
            MeasureKeyChange {
                measure_index: 2,
                new_key: key(1, KeyMode::Major)?,
            },
            MeasureKeyChange {
                measure_index: 2,
                new_key: key(2, KeyMode::Major)?,
            },
        ],
    );
    assert!(matches!(
        conflict_err,
        Err(ScoreRuleError::ConflictingKeyChange { measure_index: 2 })
    ));
    if let Err(err) = conflict_err {
        assert!(err.to_string().contains("冲突的重复调号变更"));
    }

    let mut orphan_tie = note(20, 1, 0, DiatonicLetter::E, Accidental::Flat, 4);
    orphan_tie.is_tied_from_previous = true;
    let orphan_err = resolver.resolve(&[orphan_tie], &[]);
    assert!(matches!(
        orphan_err,
        Err(ScoreRuleError::TieWithoutPrecedingNote {
            event_id: 20,
            measure_index: 1,
        })
    ));
    if let Err(err) = orphan_err {
        assert!(err.to_string().contains("未找到匹配的前序延音线起点"));
    }

    let mut tie_start = note(30, 0, 1440, DiatonicLetter::E, Accidental::Flat, 4);
    tie_start.ties_to_next = true;
    let mut tie_bad = note(31, 1, 0, DiatonicLetter::E, Accidental::Natural, 4);
    tie_bad.is_tied_from_previous = true;
    let mismatch_err = resolver.resolve(&[tie_start, tie_bad], &[]);
    assert!(matches!(
        mismatch_err,
        Err(ScoreRuleError::TiePitchMismatch {
            event_id: 31,
            expected: Accidental::Flat,
            actual: Accidental::Natural,
        })
    ));
    if let Err(err) = mismatch_err {
        assert!(err.to_string().contains("延音线临时记号不一致"));
    }

    for glyph in [
        AccidentalGlyph::None,
        AccidentalGlyph::DoubleFlat,
        AccidentalGlyph::Flat,
        AccidentalGlyph::Natural,
        AccidentalGlyph::Sharp,
        AccidentalGlyph::DoubleSharp,
        AccidentalGlyph::NaturalSharp,
        AccidentalGlyph::NaturalFlat,
    ] {
        assert!(!glyph.label_zh().is_empty());
        let _ = glyph.symbol();
    }
    Ok(())
}
