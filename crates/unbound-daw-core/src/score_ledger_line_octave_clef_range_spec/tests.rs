use super::*;

fn make_note(id: u64, tick: u64, letter: DiatonicLetter, octave: i8, alter: i8) -> NoteEventSpec {
    let pitch = DiatonicPitch {
        letter,
        octave,
        alter,
    };
    NoteEventSpec {
        id,
        tick,
        pitch,
        active_octave_sign: OctaveSign::None,
    }
}

#[test]
fn midi_roundtrip_and_validation() {
    let c4 = DiatonicPitch::new(DiatonicLetter::C, 4, 0);
    assert_eq!(c4.as_ref().ok().and_then(|p| p.midi_note().ok()), Some(60));
    assert_eq!(c4.ok().map(|p| p.diatonic_step()), Some(28));

    let sharp = DiatonicPitch::from_midi_note(61, false);
    assert_eq!(
        sharp.ok().map(|p| (p.letter, p.octave, p.alter)),
        Some((DiatonicLetter::C, 4, 1))
    );

    let flat = DiatonicPitch::from_midi_note(61, true);
    assert_eq!(
        flat.ok().map(|p| (p.letter, p.octave, p.alter)),
        Some((DiatonicLetter::D, 4, -1))
    );

    let invalid = DiatonicPitch::new(DiatonicLetter::C, 10, 0);
    assert!(matches!(
        invalid,
        Err(LedgerClefError::OctaveOutOfRange { octave: 10 })
    ));
    if let Err(err) = invalid {
        assert!(err.message_zh().contains("八度"));
    }

    let invalid_alter = DiatonicPitch::new(DiatonicLetter::C, 4, 3);
    assert!(matches!(
        invalid_alter,
        Err(LedgerClefError::AlterOutOfRange { alter: 3 })
    ));
}

#[test]
fn treble_and_bass_ledger_line_counts() {
    let e4 = DiatonicPitch {
        letter: DiatonicLetter::E,
        octave: 4,
        alter: 0,
    };
    let f5 = DiatonicPitch {
        letter: DiatonicLetter::F,
        octave: 5,
        alter: 0,
    };
    let c4 = DiatonicPitch {
        letter: DiatonicLetter::C,
        octave: 4,
        alter: 0,
    };
    let a5 = DiatonicPitch {
        letter: DiatonicLetter::A,
        octave: 5,
        alter: 0,
    };
    let c6 = DiatonicPitch {
        letter: DiatonicLetter::C,
        octave: 6,
        alter: 0,
    };
    let g5 = DiatonicPitch {
        letter: DiatonicLetter::G,
        octave: 5,
        alter: 0,
    };

    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, e4, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::InsideStaff, 0))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, f5, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::InsideStaff, 0))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, g5, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::InsideStaff, 0))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, c4, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::BelowStaff(1), 1))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, a5, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::AboveStaff(1), 1))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Treble, c6, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::AboveStaff(2), 2))
    );
    assert_eq!(
        calculate_ledger_position(ClefKind::Bass, c4, OctaveSign::None)
            .ok()
            .map(|r| (r.2, r.3)),
        Some((LedgerPosition::AboveStaff(1), 1))
    );
}

#[test]
fn suggest_octave_sign_for_extreme_pitches() {
    let config = default_policy_config();
    let e7 = DiatonicPitch {
        letter: DiatonicLetter::E,
        octave: 7,
        alter: 0,
    };
    let suggestion_hi = suggest_octave_sign(ClefKind::Treble, e7, &config);
    assert_eq!(suggestion_hi.ok(), Some((OctaveSign::QuindicesimaAlta, 0)));

    let b6 = DiatonicPitch {
        letter: DiatonicLetter::B,
        octave: 6,
        alter: 0,
    };
    let mut cfg_8va = default_policy_config();
    cfg_8va.allow_quindicesima = false;
    let suggestion_8va = suggest_octave_sign(ClefKind::Treble, b6, &cfg_8va);
    assert_eq!(suggestion_8va.ok(), Some((OctaveSign::OttavaAlta, 1)));

    let mut no_15ma = default_policy_config();
    no_15ma.allow_quindicesima = false;
    let fallback_8va = suggest_octave_sign(ClefKind::Treble, e7, &no_15ma);
    assert_eq!(fallback_8va.ok(), Some((OctaveSign::OttavaAlta, 3)));

    let c2 = DiatonicPitch {
        letter: DiatonicLetter::C,
        octave: 2,
        alter: 0,
    };
    let suggestion_lo = suggest_octave_sign(ClefKind::Treble, c2, &config);
    assert_eq!(suggestion_lo.ok(), Some((OctaveSign::QuindicesimaBassa, 1)));
}

#[test]
fn clef_recommendation_prefers_best_range_fit() {
    let config = default_policy_config();
    let low_phrase = vec![
        make_note(1, 0, DiatonicLetter::G, 2, 0),
        make_note(2, 480, DiatonicLetter::B, 2, 0),
        make_note(3, 960, DiatonicLetter::D, 3, 0),
        make_note(4, 1440, DiatonicLetter::F, 3, 0),
        make_note(5, 1920, DiatonicLetter::A, 3, 0),
    ];

    let rec = recommend_best_clef(&low_phrase, &config);
    assert!(rec.is_ok());
    if let Ok((clef, scores)) = rec {
        assert_eq!(clef, ClefKind::Bass);
        let bass_score = scores.get(&ClefKind::Bass);
        assert_eq!(bass_score.map(|s| s.in_staff_count), Some(5));
        assert_eq!(bass_score.map(|s| s.total_ledger_lines), Some(0));
    }

    let alto_phrase = vec![
        make_note(10, 0, DiatonicLetter::F, 3, 0),
        make_note(11, 480, DiatonicLetter::A, 3, 0),
        make_note(12, 960, DiatonicLetter::C, 4, 0),
        make_note(13, 1440, DiatonicLetter::E, 4, 0),
        make_note(14, 1920, DiatonicLetter::G, 4, 0),
    ];
    let alto_rec = recommend_best_clef(&alto_phrase, &config);
    assert_eq!(alto_rec.ok().map(|r| r.0), Some(ClefKind::Alto));
}

#[test]
fn audit_detects_violations_and_builds_octave_spans() {
    let mut config = default_policy_config();
    config.allow_quindicesima = false;
    let notes = vec![
        make_note(1, 0, DiatonicLetter::G, 4, 0),
        make_note(2, 480, DiatonicLetter::B, 6, 0),
        make_note(3, 960, DiatonicLetter::C, 7, 0),
        make_note(4, 1440, DiatonicLetter::D, 7, 0),
        make_note(5, 1920, DiatonicLetter::G, 4, 0),
        make_note(6, 2400, DiatonicLetter::E, 6, 0),
    ];

    let report = audit_score_ledger_lines(ClefKind::Treble, &notes, &config);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.current_clef, ClefKind::Treble);
        assert_eq!(rep.warning_count, 1);
        assert_eq!(rep.violation_count, 3);
        assert_eq!(rep.octave_suggestions.len(), 1);
        let span = &rep.octave_suggestions[0];
        assert_eq!(span.sign, OctaveSign::OttavaAlta);
        assert_eq!(span.start_tick, 480);
        assert_eq!(span.end_tick, 1440);
        assert_eq!(span.note_ids, vec![2, 3, 4]);
        assert!(rep.summary_zh.contains("高音谱号"));
        assert!(matches!(rep.ledger_histogram.get(&0).copied(), Some(n) if n >= 2));
    }
}

#[test]
fn policy_and_input_validation_errors_are_chinese() {
    let mut bad_limit = default_policy_config();
    bad_limit.max_ledger_lines_above = 0;
    let err1 = validate_policy_config(&bad_limit);
    assert!(matches!(
        err1,
        Err(LedgerClefError::InvalidLedgerLimit { .. })
    ));
    if let Err(e) = err1 {
        assert!(e.to_string().contains("加线数量上限非法"));
    }

    let mut bad_warn = default_policy_config();
    bad_warn.warning_ledger_lines = 5;
    let err2 = validate_policy_config(&bad_warn);
    assert!(matches!(
        err2,
        Err(LedgerClefError::InvalidWarningThreshold { .. })
    ));

    let mut empty_clefs = default_policy_config();
    empty_clefs.allowed_clefs.clear();
    let err3 = validate_policy_config(&empty_clefs);
    assert!(matches!(err3, Err(LedgerClefError::EmptyAllowedClefs)));

    let config = default_policy_config();
    let err_empty = audit_score_ledger_lines(ClefKind::Treble, &[], &config);
    assert!(matches!(err_empty, Err(LedgerClefError::EmptyNoteSequence)));

    let dup_notes = vec![
        make_note(7, 0, DiatonicLetter::C, 4, 0),
        make_note(7, 480, DiatonicLetter::D, 4, 0),
    ];
    let err_dup = audit_score_ledger_lines(ClefKind::Treble, &dup_notes, &config);
    assert!(matches!(
        err_dup,
        Err(LedgerClefError::DuplicateNoteId { id: 7 })
    ));

    let err_clef = audit_score_ledger_lines(
        ClefKind::Soprano,
        &[make_note(1, 0, DiatonicLetter::C, 4, 0)],
        &config,
    );
    assert!(matches!(
        err_clef,
        Err(LedgerClefError::ClefNotAllowed {
            clef: ClefKind::Soprano
        })
    ));
}
