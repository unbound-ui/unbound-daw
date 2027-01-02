use super::*;

fn make_note(
    event_id: u64,
    measure_index: u32,
    tick_in_measure: u32,
    staff_id: u16,
    voice_id: u8,
    octave: i8,
    step: DiatonicStep,
    accidental: AccidentalKind,
) -> AccidentalNoteInput {
    AccidentalNoteInput {
        event_id,
        measure_index,
        tick_in_measure,
        staff_id,
        voice_id,
        octave,
        step,
        accidental,
        is_tied_continuation: false,
        ends_tie: false,
        force_display: None,
    }
}

#[test]
fn diatonic_step_and_accidental_helpers_work() {
    for idx in 0..7 {
        let step = DiatonicStep::from_index(idx);
        assert!(step.is_some());
        if let Some(s) = step {
            assert_eq!(s.index(), idx);
            assert!(!s.symbol().is_empty());
            assert!((0..=11).contains(&s.natural_semitone()));
        }
    }
    assert_eq!(DiatonicStep::from_index(7), None);

    for offset in -2..=2 {
        let kind = AccidentalKind::from_semitone_offset(offset);
        assert!(kind.is_ok());
        if let Ok(k) = kind {
            assert_eq!(k.semitone_offset(), offset);
            assert!(!k.label_zh().is_empty());
        }
    }
    assert!(AccidentalKind::DoubleFlat.is_double());
    assert!(AccidentalKind::DoubleSharp.is_double());
    assert!(!AccidentalKind::Sharp.is_double());
    assert!(AccidentalKind::from_semitone_offset(3).is_err());
}

#[test]
fn key_signature_mapping_and_conflict_detection() {
    let ks_c = KeySignatureSpec::new(0);
    assert!(ks_c.is_ok());
    let ks_d = KeySignatureSpec::new(2);
    assert!(ks_d.is_ok());
    let ks_bb = KeySignatureSpec::new(-2);
    assert!(ks_bb.is_ok());
    assert!(KeySignatureSpec::new(8).is_err());
    assert!(KeySignatureSpec::new(-8).is_err());

    if let (Ok(c), Ok(d), Ok(bb)) = (ks_c, ks_d, ks_bb) {
        assert_eq!(c.fifths(), 0);
        assert_eq!(
            c.accidental_for_step(DiatonicStep::F),
            AccidentalKind::Natural
        );
        assert_eq!(
            d.accidental_for_step(DiatonicStep::F),
            AccidentalKind::Sharp
        );
        assert_eq!(
            d.accidental_for_step(DiatonicStep::C),
            AccidentalKind::Sharp
        );
        assert_eq!(
            d.accidental_for_step(DiatonicStep::G),
            AccidentalKind::Natural
        );
        assert_eq!(d.effective_alterations().len(), 2);

        assert_eq!(
            bb.accidental_for_step(DiatonicStep::B),
            AccidentalKind::Flat
        );
        assert_eq!(
            bb.accidental_for_step(DiatonicStep::E),
            AccidentalKind::Flat
        );
        assert_eq!(
            bb.accidental_for_step(DiatonicStep::A),
            AccidentalKind::Natural
        );
        assert!(d.has_cancellation_conflict(c, DiatonicStep::F));
        assert!(!d.has_cancellation_conflict(c, DiatonicStep::G));
    }
}

#[test]
fn spelled_note_identity_midi_bounds() {
    let middle_c = SpelledNoteIdentity {
        staff_id: 1,
        octave: 4,
        step: DiatonicStep::C,
        accidental: AccidentalKind::Natural,
    };
    assert_eq!(middle_c.midi_semitone(), Ok(60));
    assert_eq!(
        middle_c.to_key(),
        WrittenPitchKey {
            staff_id: 1,
            octave: 4,
            step: DiatonicStep::C,
        }
    );

    let out_of_range = SpelledNoteIdentity {
        staff_id: 1,
        octave: 9,
        step: DiatonicStep::B,
        accidental: AccidentalKind::Sharp,
    };
    assert!(out_of_range.midi_semitone().is_err());
}

#[test]
fn modern_bar_scope_suppresses_repeats_and_reminds_next_bar() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(1, 0, 0, 1, 1, 4, DiatonicStep::F, AccidentalKind::Sharp),
            make_note(2, 0, 480, 1, 1, 4, DiatonicStep::F, AccidentalKind::Sharp),
            make_note(3, 1, 0, 1, 1, 4, DiatonicStep::F, AccidentalKind::Natural),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(report.results.len(), 3);
    assert_eq!(
        report.results[0].display_kind,
        AccidentalDisplayKind::Mandatory
    );
    assert_eq!(
        report.results[0].rendered_accidental,
        Some(AccidentalKind::Sharp)
    );
    assert_eq!(report.results[1].display_kind, AccidentalDisplayKind::None);
    assert_eq!(report.results[1].rendered_accidental, None);
    assert_eq!(
        report.results[2].display_kind,
        AccidentalDisplayKind::CourtesyParenthesized
    );
    assert_eq!(
        report.results[2].reason,
        CourtesyReason::PreviousBarAlteration
    );
    assert!(report.results[2].parenthesized);
    assert_eq!(report.mandatory_count, 1);
    assert_eq!(report.suppressed_count, 1);
    assert_eq!(report.courtesy_count, 1);
    assert_eq!(
        report
            .by_reason_counts
            .get(&CourtesyReason::PreviousBarAlteration),
        Some(&1)
    );
}

#[test]
fn cross_octave_in_same_bar_triggers_courtesy() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(10, 0, 0, 1, 1, 4, DiatonicStep::C, AccidentalKind::Sharp),
            make_note(
                11,
                0,
                480,
                1,
                1,
                5,
                DiatonicStep::C,
                AccidentalKind::Natural,
            ),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(
        report.results[1].display_kind,
        AccidentalDisplayKind::CourtesyParenthesized
    );
    assert_eq!(report.results[1].reason, CourtesyReason::CrossOctaveSameBar);
}

#[test]
fn bar_all_octaves_mode_applies_across_octaves() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let mut policy = AccidentalScopePolicy::modern_standard();
    policy.scope_mode = AccidentalScopeMode::BarAllOctaves;

    let input = AccidentalScopePlanInput {
        policy,
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(20, 0, 0, 1, 1, 4, DiatonicStep::G, AccidentalKind::Flat),
            make_note(21, 0, 480, 1, 1, 5, DiatonicStep::G, AccidentalKind::Flat),
            make_note(
                22,
                0,
                960,
                1,
                1,
                5,
                DiatonicStep::G,
                AccidentalKind::Natural,
            ),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(
        report.results[0].display_kind,
        AccidentalDisplayKind::Mandatory
    );
    assert_eq!(report.results[1].display_kind, AccidentalDisplayKind::None);
    assert_eq!(
        report.results[2].display_kind,
        AccidentalDisplayKind::Mandatory
    );
}

#[test]
fn key_signature_change_triggers_courtesy_for_changed_steps() {
    let ks_c = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let ks_g = match KeySignatureSpec::new(1) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let mut key_changes = BTreeMap::new();
    key_changes.insert(1, ks_g);

    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks_c,
        measure_key_changes: key_changes,
        notes: vec![
            make_note(30, 0, 0, 1, 1, 4, DiatonicStep::F, AccidentalKind::Natural),
            make_note(31, 1, 0, 1, 1, 4, DiatonicStep::F, AccidentalKind::Sharp),
            make_note(
                32,
                1,
                480,
                1,
                1,
                4,
                DiatonicStep::C,
                AccidentalKind::Natural,
            ),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(report.results[1].reason, CourtesyReason::KeySignatureChange);
    assert_eq!(
        report.results[1].display_kind,
        AccidentalDisplayKind::CourtesyParenthesized
    );
    assert_eq!(report.results[2].display_kind, AccidentalDisplayKind::None);
}

#[test]
fn double_accidental_cancellation_sets_natural_prefix_flag() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(
                40,
                0,
                0,
                1,
                1,
                4,
                DiatonicStep::F,
                AccidentalKind::DoubleSharp,
            ),
            make_note(41, 0, 480, 1, 1, 4, DiatonicStep::F, AccidentalKind::Sharp),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert!(report.results[1].needs_cancel_natural_prefix);
    assert_eq!(
        report.results[1].reason,
        CourtesyReason::CancelDoubleAccidental
    );
    assert_eq!(report.cancel_prefix_count, 1);
}

#[test]
fn strict_cautionary_triggers_on_cross_voice_same_staff() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::strict_cautionary(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(50, 0, 0, 1, 1, 4, DiatonicStep::B, AccidentalKind::Flat),
            make_note(51, 0, 480, 1, 2, 4, DiatonicStep::B, AccidentalKind::Flat),
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(
        report.results[1].reason,
        CourtesyReason::CrossVoiceSameStaff
    );
    assert_eq!(
        report.results[1].display_kind,
        AccidentalDisplayKind::CourtesyParenthesized
    );
}

#[test]
fn atonal_explicit_marks_every_note_and_force_override_wins() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let mut forced_hide = make_note(61, 0, 480, 1, 1, 4, DiatonicStep::D, AccidentalKind::Sharp);
    forced_hide.force_display = Some(false);
    let mut forced_show = make_note(
        62,
        0,
        960,
        1,
        1,
        4,
        DiatonicStep::E,
        AccidentalKind::Natural,
    );
    forced_show.force_display = Some(true);

    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::atonal_explicit(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(60, 0, 0, 1, 1, 4, DiatonicStep::D, AccidentalKind::Sharp),
            forced_hide,
            forced_show,
        ],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(
        report.results[0].display_kind,
        AccidentalDisplayKind::Mandatory
    );
    assert_eq!(report.results[1].display_kind, AccidentalDisplayKind::None);
    assert_eq!(
        report.results[2].display_kind,
        AccidentalDisplayKind::UserForced
    );
    assert_eq!(report.results[2].reason, CourtesyReason::UserOverride);
}

#[test]
fn tie_across_barline_restatement_works() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };
    let mut tied_note = make_note(71, 1, 0, 1, 1, 4, DiatonicStep::A, AccidentalKind::Flat);
    tied_note.is_tied_continuation = true;
    tied_note.ends_tie = true;
    let mut first_note = make_note(70, 0, 960, 1, 1, 4, DiatonicStep::A, AccidentalKind::Flat);
    first_note.ends_tie = false;

    let mut starter_tie = make_note(72, 0, 1440, 1, 1, 4, DiatonicStep::E, AccidentalKind::Flat);
    starter_tie.is_tied_continuation = true;
    starter_tie.ends_tie = false;
    let re_attack = make_note(73, 1, 480, 1, 1, 4, DiatonicStep::E, AccidentalKind::Flat);

    let input = AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![first_note, starter_tie, tied_note, re_attack],
    };

    let report = match evaluate_accidental_scope(&input) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    assert_eq!(report.results[2].display_kind, AccidentalDisplayKind::None);
    assert_eq!(report.results[3].reason, CourtesyReason::AfterTiedBarline);
    assert_eq!(
        report.results[3].display_kind,
        AccidentalDisplayKind::TieRestatement
    );
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let ks = match KeySignatureSpec::new(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "意外错误：{}", e);
            return;
        }
    };

    let mut bad_policy = AccidentalScopePolicy::modern_standard();
    bad_policy.courtesy_rule.repeat_courtesy_lookback_bars = 9;
    let err_lookback = evaluate_accidental_scope(&AccidentalScopePlanInput {
        policy: bad_policy,
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: Vec::new(),
    });
    assert!(err_lookback.is_err());
    if let Err(e) = err_lookback {
        assert!(e.to_string().contains("越界"));
    }

    let dup_err = evaluate_accidental_scope(&AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![
            make_note(99, 0, 0, 1, 1, 4, DiatonicStep::C, AccidentalKind::Natural),
            make_note(
                99,
                0,
                480,
                1,
                1,
                4,
                DiatonicStep::D,
                AccidentalKind::Natural,
            ),
        ],
    });
    assert!(dup_err.is_err());
    if let Err(e) = dup_err {
        assert!(e.to_string().contains("重复"));
    }

    let oct_err = evaluate_accidental_scope(&AccidentalScopePlanInput {
        policy: AccidentalScopePolicy::modern_standard(),
        initial_key_signature: ks,
        measure_key_changes: BTreeMap::new(),
        notes: vec![make_note(
            100,
            0,
            0,
            1,
            1,
            10,
            DiatonicStep::C,
            AccidentalKind::Natural,
        )],
    });
    assert!(oct_err.is_err());
    if let Err(e) = oct_err {
        assert!(e.to_string().contains("八度"));
    }
}
