use super::*;

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            loop {}
        }
    }
}

fn build_sample_score(catalog: &InstrumentCatalog, policy: &SpellingPolicy) -> OrchestralScore {
    let concert_key = must_ok(KeySignature::new(0, KeyMode::Major));
    let mut score = must_ok(OrchestralScore::new(
        "第一交响曲选段",
        ScorePitchMode::Concert,
        concert_key,
    ));
    let fl_spec = must_ok(catalog.get("flute_c"));
    let mut fl = must_ok(ScorePart::new(
        "flute_1",
        "flute_c",
        "第一长笛",
        ScorePitchMode::Concert,
        concert_key,
        fl_spec,
        policy,
    ));
    must_ok(fl.add_note(must_ok(ScoreNoteEvent::new(
        "fl_1",
        1,
        0,
        480,
        must_ok(Pitch::new(Letter::C, 0, 5)),
    ))));
    must_ok(fl.add_note(must_ok(ScoreNoteEvent::new(
        "fl_2",
        1,
        480,
        480,
        must_ok(Pitch::new(Letter::E, 0, 5)),
    ))));
    must_ok(fl.add_note(must_ok(ScoreNoteEvent::new(
        "fl_3",
        2,
        0,
        480,
        must_ok(Pitch::new(Letter::G, 0, 5)),
    ))));
    fl.sort_notes();
    must_ok(score.add_part(fl));

    let cl_spec = must_ok(catalog.get("clarinet_bb"));
    let mut cl = must_ok(ScorePart::new(
        "clarinet_1",
        "clarinet_bb",
        "降B调第一单簧管",
        ScorePitchMode::Concert,
        concert_key,
        cl_spec,
        policy,
    ));
    must_ok(cl.add_note(must_ok(ScoreNoteEvent::new(
        "cl_1",
        1,
        0,
        480,
        must_ok(Pitch::new(Letter::C, 0, 4)),
    ))));
    must_ok(cl.add_note(must_ok(ScoreNoteEvent::new(
        "cl_2",
        1,
        480,
        480,
        must_ok(Pitch::new(Letter::F, 1, 4)),
    ))));
    must_ok(cl.add_note(must_ok(ScoreNoteEvent::new(
        "cl_3",
        2,
        0,
        480,
        must_ok(Pitch::new(Letter::F, 0, 4)),
    ))));
    must_ok(score.add_part(cl));

    let hn_spec = must_ok(catalog.get("horn_f"));
    let mut hn = must_ok(ScorePart::new(
        "horn_1",
        "horn_f",
        "F调第一圆号",
        ScorePitchMode::Concert,
        concert_key,
        hn_spec,
        policy,
    ));
    must_ok(hn.add_note(must_ok(ScoreNoteEvent::new(
        "hn_1",
        1,
        0,
        960,
        must_ok(Pitch::new(Letter::C, 0, 4)),
    ))));
    must_ok(hn.add_note(must_ok(ScoreNoteEvent::new(
        "hn_2",
        2,
        0,
        960,
        must_ok(Pitch::new(Letter::G, 0, 3)),
    ))));
    must_ok(score.add_part(hn));
    score
}

#[test]
fn test_letter_basics_and_parsing() {
    assert_eq!(Letter::all().len(), 7);
    assert_eq!(Letter::C.next(), Letter::D);
    assert_eq!(Letter::C.prev(), Letter::B);
    assert_eq!(Letter::B.next(), Letter::C);
    assert_eq!(Letter::from_diatonic_index(7), Letter::C);
    assert_eq!(Letter::from_diatonic_index(-1), Letter::B);
    assert_eq!(Letter::F.natural_semitone(), 5);
    assert_eq!(Letter::G.as_str(), "G");
    assert_eq!(must_ok(Letter::parse_char('c')), Letter::C);
    assert_eq!(must_ok(Letter::parse_char('g')), Letter::G);
    assert!(Letter::parse_char('X').is_err());
}

#[test]
fn test_pitch_midi_and_formatting() {
    let c4 = must_ok(Pitch::new(Letter::C, 0, 4));
    assert_eq!(must_ok(c4.to_midi()), 60);
    assert_eq!(c4.pitch_class(), 0);
    assert_eq!(c4.format_scientific(), "C4");
    assert_eq!(c4.format_chinese(), "本位C4");
    assert_eq!(c4.accidental_symbol(), "");
    assert_eq!(c4.accidental_zh(), "本位");
    assert_eq!(c4.letter(), Letter::C);
    assert_eq!(c4.alter(), 0);
    assert_eq!(c4.octave(), 4);

    let fs4 = must_ok(Pitch::new(Letter::F, 1, 4));
    let gb4 = must_ok(Pitch::new(Letter::G, -1, 4));
    assert!(fs4.is_enharmonic_with(gb4));
    assert_eq!(fs4.format_scientific(), "F#4");
    assert_eq!(gb4.format_scientific(), "Gb4");
    assert!(must_ok(Pitch::new(Letter::E, 2, 4)).has_double_accidental());
    assert!(must_ok(Pitch::new(Letter::C, -3, 5)).has_triple_accidental());
    assert_eq!(
        must_ok(Pitch::from_midi_with_bias(61, false)).format_scientific(),
        "C#4"
    );
    assert_eq!(
        must_ok(Pitch::from_midi_with_bias(61, true)).format_scientific(),
        "Db4"
    );
    assert!(Pitch::new(Letter::C, 4, 4).is_err());
    assert!(Pitch::new(Letter::C, 0, 12).is_err());
    assert!(Pitch::new(Letter::C, -1, -1).is_err());
    assert!(Pitch::from_midi_with_bias(130, false).is_err());
}

#[test]
fn test_intervals_and_key_signatures() {
    let m2_down = DiatonicInterval::major_second_down();
    let m2_up = DiatonicInterval::major_second_up();
    assert!(must_ok(m2_down.combine(m2_up)).is_unison());
    assert_eq!(m2_down.inverse(), m2_up);
    assert!(DiatonicInterval::octave_up().is_octave_only());
    assert!(DiatonicInterval::two_octaves_up().is_octave_only());
    assert!(DiatonicInterval::new(30, 50).is_err());
    assert!(
        DiatonicInterval::unison()
            .chinese_label()
            .contains("纯一度")
    );
    assert!(
        DiatonicInterval::perfect_fifth_down()
            .chinese_label()
            .contains("向下")
    );

    let c_maj = KeySignature::c_major();
    assert_eq!(c_maj.tonic_pitch_class(), 0);
    assert!(!c_maj.prefer_flats());
    assert!(!c_maj.is_theoretical_extreme());
    assert_eq!(c_maj.format_label_zh(), "C大调");

    let d_maj = must_ok(KeySignature::new(2, KeyMode::Major));
    assert_eq!(d_maj.tonic_pitch_class(), 2);
    assert_eq!(d_maj.alteration_map().get(&Letter::F).copied(), Some(1));
    assert_eq!(d_maj.alteration_map().get(&Letter::C).copied(), Some(1));

    let fs_maj = must_ok(KeySignature::new(6, KeyMode::Major));
    assert!(fs_maj.is_theoretical_extreme());
    assert_eq!(fs_maj.enharmonic_equivalent().map(|k| k.fifths()), Some(-6));
    let (next_k, simplified) = must_ok(fs_maj.transpose_by_interval(m2_up, true));
    assert!(simplified);
    assert_eq!(next_k.fifths(), -4);
    assert_eq!(next_k.transpose_raw_fifths(2), -2);

    let a_min = must_ok(KeySignature::new(0, KeyMode::Minor));
    assert_eq!(a_min.tonic_pitch_class(), 9);
    assert_eq!(a_min.format_label_zh(), "A小调");
    assert!(KeySignature::new(8, KeyMode::Major).is_err());
}

#[test]
fn test_enharmonic_spelling_engine() {
    let key_d = must_ok(KeySignature::new(2, KeyMode::Major));
    let key_eb = must_ok(KeySignature::new(-3, KeyMode::Major));
    let policy = SpellingPolicy::default();

    let cs = must_ok(EnharmonicSpellingEngine::candidates_for_midi(
        66,
        key_d,
        EnharmonicDirection::PreferSharps,
        &policy,
    ));
    assert_eq!(cs[0].pitch.format_scientific(), "F#4");

    let cf = must_ok(EnharmonicSpellingEngine::candidates_for_midi(
        66,
        key_eb,
        EnharmonicDirection::PreferFlats,
        &policy,
    ));
    assert_eq!(cf[0].pitch.format_scientific(), "Gb4");

    let strict = SpellingPolicy::strict_no_double();
    let (rp, did) = must_ok(EnharmonicSpellingEngine::respell_if_needed(
        must_ok(Pitch::new(Letter::F, 2, 4)),
        key_d,
        &strict,
    ));
    assert!(did);
    assert_eq!(rp.format_scientific(), "G4");

    let asc = must_ok(EnharmonicSpellingEngine::respell_for_melodic_context(
        Some(must_ok(Pitch::new(Letter::C, 0, 4))),
        must_ok(Pitch::new(Letter::D, -1, 4)),
        Some(must_ok(Pitch::new(Letter::D, 0, 4))),
        KeySignature::c_major(),
        &policy,
    ));
    assert_eq!(asc.format_scientific(), "C#4");

    let desc = must_ok(EnharmonicSpellingEngine::respell_for_melodic_context(
        Some(must_ok(Pitch::new(Letter::D, 0, 4))),
        must_ok(Pitch::new(Letter::C, 1, 4)),
        Some(must_ok(Pitch::new(Letter::C, 0, 4))),
        KeySignature::c_major(),
        &policy,
    ));
    assert_eq!(desc.format_scientific(), "Db4");

    let bad = SpellingPolicy {
        max_abs_alter: 5,
        ..SpellingPolicy::default()
    };
    assert!(bad.validate().is_err());
}

#[test]
fn test_instrument_catalog_integrity() {
    let catalog = InstrumentCatalog::standard_orchestra();
    assert!(catalog.len() >= 25);
    for spec in catalog.all_sorted() {
        assert!(spec.verify_inverse_consistency());
        assert!(spec.supports_clef(spec.default_clef));
    }
    assert!(
        catalog
            .ids_by_family(InstrumentFamily::Woodwind)
            .contains(&String::from("clarinet_bb"))
    );
    assert!(
        catalog
            .ids_by_family(InstrumentFamily::Brass)
            .contains(&String::from("horn_f"))
    );
    let bb_cl = must_ok(catalog.get("clarinet_bb"));
    assert!(bb_cl.is_transposing());
    assert_eq!(must_ok(compute_written_midi_for_instrument(bb_cl, 60)), 62);
    assert_eq!(must_ok(compute_concert_midi_for_instrument(bb_cl, 62)), 60);
    let picc = must_ok(catalog.get("piccolo_c"));
    assert_eq!(must_ok(compute_written_midi_for_instrument(picc, 84)), 72);
    let glock = must_ok(catalog.get("glockenspiel_c"));
    assert_eq!(must_ok(compute_written_midi_for_instrument(glock, 96)), 72);
    assert!(catalog.get("nonexistent").is_err());
}

#[test]
fn test_bidirectional_switch_and_round_trip() {
    let catalog = InstrumentCatalog::standard_orchestra();
    let policy = SpellingPolicy::default();
    let score = build_sample_score(&catalog, &policy);
    must_ok(validate_score_integrity(&score, &catalog));

    let (written, report) = must_ok(TranspositionSwitchEngine::switch_score_mode(
        &score,
        &catalog,
        ScorePitchMode::Written,
        &policy,
    ));
    assert_eq!(written.global_mode, ScorePitchMode::Written);
    assert_eq!(report.total_converted, 8);
    let cl = must_ok(written.get_part("clarinet_1"));
    assert_eq!(cl.written_key.fifths(), 2);
    assert_eq!(cl.notes[0].pitch.format_scientific(), "D4");
    assert_eq!(cl.notes[1].pitch.format_scientific(), "G#4");
    let hn = must_ok(written.get_part("horn_1"));
    assert_eq!(hn.written_key.fifths(), 0);
    assert_eq!(hn.notes[0].pitch.format_scientific(), "G4");

    let (back, _) = must_ok(TranspositionSwitchEngine::switch_score_mode(
        &written,
        &catalog,
        ScorePitchMode::Concert,
        &policy,
    ));
    for (id, orig) in &score.parts {
        assert!(are_parts_enharmonically_equivalent(
            orig,
            must_ok(back.get_part(id))
        ));
    }
    for v in must_ok(TranspositionSwitchEngine::verify_round_trip_score(
        &score, &catalog, &policy,
    )) {
        assert!(v.is_midi_lossless);
        assert_eq!(v.midi_matches, v.checked_notes);
    }
}

#[test]
fn test_horn_convention_switching() {
    let catalog = InstrumentCatalog::standard_orchestra();
    let policy = SpellingPolicy::default();
    let hn_spec = must_ok(catalog.get("horn_f"));
    let mut part = must_ok(ScorePart::new(
        "horn_low",
        "horn_f",
        "低音圆号",
        ScorePitchMode::Written,
        KeySignature::c_major(),
        hn_spec,
        &policy,
    ));
    part.active_clef = ClefKind::Bass;
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "h1",
        1,
        0,
        480,
        must_ok(Pitch::new(Letter::G, 0, 3)),
    ))));

    let old_conv = must_ok(TranspositionSwitchEngine::switch_horn_convention(
        &part,
        hn_spec,
        HornNotationConvention::OldBassClefLow,
    ));
    assert_eq!(old_conv.notes[0].pitch.format_scientific(), "G2");
    let back = must_ok(TranspositionSwitchEngine::switch_horn_convention(
        &old_conv,
        hn_spec,
        HornNotationConvention::ModernSoundingBassClef,
    ));
    assert_eq!(back.notes[0].pitch.format_scientific(), "G3");
    assert!(
        TranspositionSwitchEngine::switch_horn_convention(
            &part,
            must_ok(catalog.get("flute_c")),
            HornNotationConvention::OldBassClefLow,
        )
        .is_err()
    );
}

#[test]
fn test_accidental_resolver_barline_and_courtesy() {
    let catalog = InstrumentCatalog::standard_orchestra();
    let policy = SpellingPolicy::default();
    let mut part = must_ok(ScorePart::new(
        "fl_acc",
        "flute_c",
        "长笛变音测试",
        ScorePitchMode::Concert,
        KeySignature::c_major(),
        must_ok(catalog.get("flute_c")),
        &policy,
    ));
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "n1",
        1,
        0,
        480,
        must_ok(Pitch::new(Letter::F, 1, 4)),
    ))));
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "n2",
        1,
        480,
        480,
        must_ok(Pitch::new(Letter::F, 1, 4)),
    ))));
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "n3",
        1,
        960,
        480,
        must_ok(Pitch::new(Letter::F, 0, 4)),
    ))));
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "n4",
        2,
        0,
        480,
        must_ok(Pitch::new(Letter::G, 1, 4)),
    ))));
    must_ok(part.add_note(must_ok(ScoreNoteEvent::new(
        "n5",
        3,
        0,
        480,
        must_ok(Pitch::new(Letter::G, 0, 4)),
    ))));
    let r = AccidentalResolver::resolve_part(&part, &policy);
    assert_eq!(r[0].visibility, AccidentalVisibility::Show);
    assert_eq!(r[1].visibility, AccidentalVisibility::Hidden);
    assert_eq!(r[2].visibility, AccidentalVisibility::ForceNaturalCancel);
    assert_eq!(r[3].visibility, AccidentalVisibility::Show);
    assert_eq!(r[4].visibility, AccidentalVisibility::CourtesyParenthesized);
}

#[test]
fn test_part_extraction_cue_notes_and_audit() {
    let catalog = InstrumentCatalog::standard_orchestra();
    let policy = SpellingPolicy::default();
    let score = build_sample_score(&catalog, &policy);
    let extracted = must_ok(TranspositionAuditEngine::extract_part_for_player(
        &score,
        &catalog,
        "clarinet_1",
        PartExtractionMode::WrittenPart,
        &policy,
    ));
    assert_eq!(extracted.part.mode, ScorePitchMode::Written);
    let cue = CueNoteSpec {
        source_part_id: String::from("flute_1"),
        target_part_id: String::from("clarinet_1"),
        start_measure: 1,
        end_measure: 1,
    };
    let cues = must_ok(TranspositionAuditEngine::render_cue_notes(
        &score, &catalog, &cue, &policy,
    ));
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].note_role, NoteRole::CueNote);
    let bad_cue = CueNoteSpec {
        start_measure: 3,
        end_measure: 1,
        ..cue
    };
    assert!(
        TranspositionAuditEngine::render_cue_notes(&score, &catalog, &bad_cue, &policy).is_err()
    );
    let audit = must_ok(TranspositionAuditEngine::audit_score(
        &score, &catalog, &policy,
    ));
    assert_eq!(audit.part_count, 3);
    assert_eq!(audit.note_count, 8);
    assert_eq!(audit.transposing_part_count, 2);
    assert_eq!(audit.out_of_range_count, 0);
    assert!(
        must_ok(TranspositionAuditEngine::export_summary_text(
            &score, &catalog, &policy
        ))
        .contains("第一交响曲选段")
    );
}

#[test]
fn test_snapshots_diffs_table_and_frequency() {
    let catalog = InstrumentCatalog::standard_orchestra();
    let policy = SpellingPolicy::default();
    let score = build_sample_score(&catalog, &policy);
    let snap_before = TranspositionAuditEngine::compute_score_snapshot(&score, "before");
    let (written, _) = must_ok(TranspositionSwitchEngine::switch_score_mode(
        &score,
        &catalog,
        ScorePitchMode::Written,
        &policy,
    ));
    let snap_after = TranspositionAuditEngine::compute_score_snapshot(&written, "after");
    let diff = TranspositionAuditEngine::compare_snapshots(&snap_before, &snap_after);
    assert!(diff.mode_changed);
    assert!(diff.added_parts.is_empty());
    assert!(diff.removed_parts.is_empty());
    assert!(!diff.changed_parts.is_empty());
    let sdiff = TranspositionAuditEngine::diff_part_spellings(
        must_ok(score.get_part("clarinet_1")),
        must_ok(written.get_part("clarinet_1")),
    );
    assert_eq!(sdiff.len(), 3);
    let table = must_ok(build_transposition_table(
        &catalog,
        KeySignature::c_major(),
        &policy,
    ));
    assert_eq!(table.len(), catalog.len());
    assert!((must_ok(midi_to_frequency_hz(69, 440.0)) - 440.0).abs() < 1e-6);
    assert!(midi_to_frequency_hz(200, 440.0).is_err());
    assert!(midi_to_frequency_hz(69, -440.0).is_err());
    assert_eq!(pitch_class_label_zh(1, false), "C#");
    assert_eq!(pitch_class_label_zh(1, true), "Db");
    let (wk, _) = must_ok(suggest_written_key_signature(
        must_ok(KeySignature::new(-2, KeyMode::Major)),
        must_ok(catalog.get("clarinet_bb")),
        &policy,
    ));
    assert_eq!(wk.fifths(), 0);
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let errors = [
        TranspositionError::MidiOutOfRange(140),
        TranspositionError::OctaveOutOfRange(12),
        TranspositionError::InvalidLetter(String::from("Z")),
        TranspositionError::AlterationOutOfRange(5),
        TranspositionError::InvalidKeyFifths(9),
        TranspositionError::InstrumentNotFound(String::from("x")),
        TranspositionError::DuplicateInstrumentId(String::from("x")),
        TranspositionError::EmptyPartId,
        TranspositionError::EmptyLabel,
        TranspositionError::PartNotFound(String::from("p")),
        TranspositionError::DuplicatePartId(String::from("p")),
        TranspositionError::DuplicateNoteId(String::from("n")),
        TranspositionError::EnharmonicLimitExceeded(1, 2),
        TranspositionError::InvalidMeasure(0),
        TranspositionError::InvalidTick(0),
        TranspositionError::PolicyViolation(String::from("冲突")),
        TranspositionError::InvalidInterval(99, 99),
        TranspositionError::InvalidReferencePitch(String::from("-1")),
        TranspositionError::KeySignatureMismatch(String::from("p"), String::from("不匹配")),
        TranspositionError::CueRangeInvalid(4, 2),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
