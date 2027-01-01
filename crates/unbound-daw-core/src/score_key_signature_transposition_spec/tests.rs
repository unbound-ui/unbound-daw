use super::*;

#[test]
fn circle_of_fifths_validation_and_accidental_orders() {
    assert!(KeySignature::new(-8, Mode::Major).is_err());
    assert!(KeySignature::new(8, Mode::Minor).is_err());
    let err = KeySignature::new(9, Mode::Major).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("五度圈"));
    }

    let d_major = KeySignature::new(2, Mode::Major);
    assert!(d_major.is_ok());
    if let Ok(k) = d_major {
        assert_eq!(k.affected_letters(), vec![PitchLetter::F, PitchLetter::C]);
        assert_eq!(k.accidental_for_letter(PitchLetter::F), Accidental::Sharp);
        assert_eq!(k.accidental_for_letter(PitchLetter::G), Accidental::Natural);
        assert_eq!(k.display_name_zh(), "D 大调");
        assert_eq!(k.relative().display_name_zh(), "B 小调");
    }

    let eb_major = KeySignature::new(-3, Mode::Major);
    assert!(eb_major.is_ok());
    if let Ok(k) = eb_major {
        assert_eq!(
            k.affected_letters(),
            vec![PitchLetter::B, PitchLetter::E, PitchLetter::A]
        );
        assert_eq!(k.accidental_for_letter(PitchLetter::B), Accidental::Flat);
        assert_eq!(k.display_name_zh(), "Eb 大调");
        assert_eq!(k.accidental_map().len(), 7);
    }
}

#[test]
fn parallel_and_enharmonic_key_relations() {
    if let Ok(c_major) = KeySignature::new(0, Mode::Major) {
        if let Ok(c_minor) = c_major.parallel() {
            assert_eq!(c_minor.fifths(), -3);
            assert_eq!(c_minor.mode(), Mode::Minor);
            assert_eq!(c_minor.display_name_zh(), "C 小调");
        } else {
            assert!(false);
        }
    }

    if let Ok(cs_major) = KeySignature::new(7, Mode::Major) {
        assert_eq!(cs_major.simplify_enharmonic().fifths(), -5);
        assert_eq!(cs_major.simplify_enharmonic().display_name_zh(), "Db 大调");
        assert_eq!(
            cs_major.circle_distance(
                KeySignature::new(-5, Mode::Major)
                    .ok()
                    .map_or(cs_major, |k| k)
            ),
            0
        );
    }

    if let Ok(fs_major) = KeySignature::new(6, Mode::Major) {
        if let Some(gb_major) = fs_major.enharmonic_equivalent() {
            assert_eq!(gb_major.fifths(), -6);
            assert_eq!(gb_major.display_name_zh(), "Gb 大调");
        } else {
            assert!(false);
        }
    }

    if let Ok(cb_major) = KeySignature::new(-7, Mode::Major) {
        assert!(cb_major.parallel().is_err());
    }
}

#[test]
fn transposing_instruments_key_signature_round_trip() {
    let concert_c = match KeySignature::new(0, Mode::Major) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };
    let concert_b = match KeySignature::new(5, Mode::Major) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };

    let bb_clarinet = TranspositionInstrumentSpec::b_flat_clarinet();
    let res_bb = transpose_key_signature(
        concert_c,
        bb_clarinet,
        TranspositionDirection::ConcertToWritten,
        false,
    );
    assert!(res_bb.is_ok());
    if let Ok(r) = res_bb {
        assert_eq!(r.target_key.fifths(), 2);
        assert_eq!(r.target_key.display_name_zh(), "D 大调");
        let back = transpose_key_signature(
            r.target_key,
            bb_clarinet,
            TranspositionDirection::WrittenToConcert,
            false,
        );
        assert!(back.is_ok());
        if let Ok(b) = back {
            assert_eq!(b.target_key, concert_c);
        }
    }

    let wrapped = transpose_key_signature(
        concert_b,
        bb_clarinet,
        TranspositionDirection::ConcertToWritten,
        true,
    );
    assert!(wrapped.is_ok());
    if let Ok(r) = wrapped {
        assert_eq!(r.target_key.fifths(), -5);
        assert!(r.enharmonic_wrapped);
    }

    let eb_alto = TranspositionInstrumentSpec::e_flat_alto_sax();
    let res_eb = transpose_key_signature(
        concert_c,
        eb_alto,
        TranspositionDirection::ConcertToWritten,
        false,
    );
    assert!(res_eb.is_ok());
    if let Ok(r) = res_eb {
        assert_eq!(r.target_key.fifths(), 3);
        assert_eq!(r.target_key.display_name_zh(), "A 大调");
    }

    let f_horn = TranspositionInstrumentSpec::f_horn();
    let res_f = transpose_key_signature(
        concert_c,
        f_horn,
        TranspositionDirection::ConcertToWritten,
        false,
    );
    assert!(res_f.is_ok());
    if let Ok(r) = res_f {
        assert_eq!(r.target_key.fifths(), 1);
        assert_eq!(r.target_key.display_name_zh(), "G 大调");
    }
}

#[test]
fn double_accidental_simplification_policies() {
    let f_double_sharp = match SpelledNote::new(PitchLetter::F, Accidental::DoubleSharp, 4) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    let g_major = match KeySignature::new(1, Mode::Major) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };
    let kept = f_double_sharp
        .apply_enharmonic_policy(EnharmonicSimplificationPolicy::PreserveSpelling, g_major);
    assert!(kept.is_ok());
    if let Ok(n) = kept {
        assert_eq!(n.format_ascii(), "Fx4");
    }

    let collapsed = f_double_sharp.apply_enharmonic_policy(
        EnharmonicSimplificationPolicy::CollapseDoubleAccidentals,
        g_major,
    );
    assert!(collapsed.is_ok());
    if let Ok(n) = collapsed {
        assert_eq!(n.format_ascii(), "G4");
        assert_eq!(n.midi_note().ok(), f_double_sharp.midi_note().ok());
    }

    let e_sharp = match SpelledNote::new(PitchLetter::E, Accidental::Sharp, 4) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    let white_simplified = e_sharp.apply_enharmonic_policy(
        EnharmonicSimplificationPolicy::SimplifyWhiteKeyAccidentals,
        g_major,
    );
    assert!(white_simplified.is_ok());
    if let Ok(n) = white_simplified {
        assert_eq!(n.format_ascii(), "F4");
    }

    let flat_key = match KeySignature::new(-3, Mode::Major) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };
    let g_sharp = match SpelledNote::new(PitchLetter::G, Accidental::Sharp, 4) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    let matched = g_sharp
        .apply_enharmonic_policy(EnharmonicSimplificationPolicy::MatchKeySignature, flat_key);
    assert!(matched.is_ok());
    if let Ok(n) = matched {
        assert_eq!(n.format_ascii(), "Ab4");
    }
}

#[test]
fn clef_offset_validation_and_recommendation() {
    let middle_c = match SpelledNote::new(PitchLetter::C, Accidental::Natural, 4) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    assert_eq!(middle_c.staff_position(ClefKind::Treble), -2);
    assert_eq!(middle_c.ledger_lines(ClefKind::Treble), 1);
    assert_eq!(middle_c.staff_position(ClefKind::Bass), 10);
    assert_eq!(middle_c.ledger_lines(ClefKind::Bass), 1);
    assert_eq!(middle_c.staff_position(ClefKind::Alto), 4);
    assert_eq!(middle_c.ledger_lines(ClefKind::Alto), 0);

    let report = middle_c.validate_clef_offset(ClefKind::Treble, 2);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.below_staff);
        assert!(!r.above_staff);
        assert!(r.within_limit);
    }

    let deep_bass = match SpelledNote::new(PitchLetter::C, Accidental::Natural, 2) {
        Ok(n) => n,
        Err(_) => return assert!(false),
    };
    let err = deep_bass.validate_clef_offset(ClefKind::Treble, 4);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.message_zh().contains("下加线"));
    }

    let bass_notes = [
        deep_bass,
        match SpelledNote::new(PitchLetter::G, Accidental::Natural, 2) {
            Ok(n) => n,
            Err(_) => return assert!(false),
        },
        match SpelledNote::new(PitchLetter::D, Accidental::Natural, 3) {
            Ok(n) => n,
            Err(_) => return assert!(false),
        },
    ];
    let rec = recommend_clef_for_range(&bass_notes, &[ClefKind::Treble, ClefKind::Bass]);
    assert_eq!(rec, Ok(ClefKind::Bass));
    assert!(recommend_clef_for_range(&[], &[ClefKind::Treble]).is_err());
    assert!(recommend_clef_for_range(&bass_notes, &[]).is_err());
}

#[test]
fn note_sequence_transposition_with_policy_and_digest() {
    let source_key = match KeySignature::new(0, Mode::Major) {
        Ok(k) => k,
        Err(_) => return assert!(false),
    };
    let notes = [
        match SpelledNote::new(PitchLetter::C, Accidental::Natural, 4) {
            Ok(n) => n,
            Err(_) => return assert!(false),
        },
        match SpelledNote::new(PitchLetter::E, Accidental::Natural, 4) {
            Ok(n) => n,
            Err(_) => return assert!(false),
        },
        match SpelledNote::new(PitchLetter::G, Accidental::Natural, 4) {
            Ok(n) => n,
            Err(_) => return assert!(false),
        },
    ];
    let inst = TranspositionInstrumentSpec::b_flat_trumpet();
    let result = transpose_notes_with_policy(
        &notes,
        source_key,
        inst,
        TranspositionDirection::ConcertToWritten,
        EnharmonicSimplificationPolicy::CollapseDoubleAccidentals,
        true,
    );
    assert!(result.is_ok());
    if let Ok((key_res, out)) = result {
        assert_eq!(key_res.target_key.fifths(), 2);
        assert_eq!(out[0].format_ascii(), "D4");
        assert_eq!(out[1].format_ascii(), "F#4");
        assert_eq!(out[2].format_ascii(), "A4");
        let result2 = transpose_key_signature(
            source_key,
            inst,
            TranspositionDirection::ConcertToWritten,
            true,
        );
        if let Ok(r2) = result2 {
            assert_eq!(key_res.digest, r2.digest);
        }
    }
}
