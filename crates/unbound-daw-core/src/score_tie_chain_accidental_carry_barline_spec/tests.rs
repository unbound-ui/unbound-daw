use super::*;

fn make_event(
    event_id: u64,
    measure_number: u32,
    pitch: SpelledPitch,
    tie: TieContinuation,
    chain_id: Option<u64>,
) -> TieChainEvent {
    TieChainEvent {
        event_id,
        staff_index: 0,
        voice_index: 0,
        measure_number,
        beat_tick: 0,
        pitch,
        tie,
        chain_id,
        barline_before: BarlineKind::Regular,
        break_before: BreakKind::None,
        is_rest: false,
        is_grace: false,
        has_explicit_restate: false,
        clef_changed_before: false,
        key_sig_before: None,
    }
}

#[test]
fn cross_barline_tie_chain_carries_sharp_and_hides_on_same_system() {
    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let f_sharp_4 = SpelledPitch {
        step: DiatonicStep::F,
        octave: 4,
        accidental: Accidental::Sharp,
    };
    let events = vec![
        make_event(1, 1, f_sharp_4, TieContinuation::Start, Some(10)),
        make_event(2, 2, f_sharp_4, TieContinuation::Continue, Some(10)),
        make_event(3, 3, f_sharp_4, TieContinuation::Stop, Some(10)),
    ];
    let report = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(report.resolved.len(), 3);
    assert_eq!(
        report.resolved[0].visibility,
        AccidentalVisibility::PrintedStandard
    );
    assert_eq!(
        report.resolved[1].visibility,
        AccidentalVisibility::HiddenCarriedByTie
    );
    assert_eq!(report.resolved[1].carried_from_measure, Some(1));
    assert_eq!(
        report.resolved[2].visibility,
        AccidentalVisibility::HiddenCarriedByTie
    );
    assert_eq!(report.resolved[2].carried_from_measure, Some(2));
    assert_eq!(report.summary.cross_barline_carries, 2);
    assert_eq!(report.summary.active_chains_remaining, 0);
    assert_eq!(report.summary.interruptions, 0);
}

#[test]
fn system_and_page_breaks_trigger_courtesy_reprint_according_to_policy() {
    let f_sharp_4 = SpelledPitch {
        step: DiatonicStep::F,
        octave: 4,
        accidental: Accidental::Sharp,
    };
    let mut ev2 = make_event(2, 2, f_sharp_4, TieContinuation::Continue, Some(20));
    ev2.break_before = BreakKind::SystemBreak;
    let mut ev3 = make_event(3, 3, f_sharp_4, TieContinuation::Stop, Some(20));
    ev3.break_before = BreakKind::PageBreak;
    let events = vec![
        make_event(1, 1, f_sharp_4, TieContinuation::Start, Some(20)),
        ev2,
        ev3,
    ];

    let engine_paren = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let report_paren = match engine_paren.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        report_paren.resolved[1].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report_paren.resolved[1].triggered_reprint_reason,
        Some(ReprintReason::SystemBreak)
    );
    assert_eq!(
        report_paren.resolved[2].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report_paren.resolved[2].triggered_reprint_reason,
        Some(ReprintReason::PageBreak)
    );
    assert_eq!(report_paren.summary.system_reprints, 1);
    assert_eq!(report_paren.summary.page_reprints, 1);

    let mut cfg_page_only = default_carry_rule_config();
    cfg_page_only.break_reprint_policy = BreakReprintPolicy::SuppressOnSystemReprintOnPage;
    let engine_page_only =
        match TieChainAccidentalCarryEngine::new(cfg_page_only, KeySignature { fifths: 0 }) {
            Ok(e) => e,
            Err(err) => {
                assert!(false, "{}", err);
                return;
            }
        };
    let report_page_only = match engine_page_only.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        report_page_only.resolved[1].visibility,
        AccidentalVisibility::HiddenCarriedByTie
    );
    assert_eq!(
        report_page_only.resolved[2].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
}

#[test]
fn post_tie_reattack_and_next_measure_natural_reminder() {
    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let c_sharp_5 = SpelledPitch {
        step: DiatonicStep::C,
        octave: 5,
        accidental: Accidental::Sharp,
    };
    let c_nat_5 = SpelledPitch {
        step: DiatonicStep::C,
        octave: 5,
        accidental: Accidental::Natural,
    };
    let events = vec![
        make_event(1, 1, c_sharp_5, TieContinuation::Start, Some(30)),
        make_event(2, 2, c_sharp_5, TieContinuation::Stop, Some(30)),
        make_event(3, 2, c_sharp_5, TieContinuation::None, None),
        make_event(4, 3, c_nat_5, TieContinuation::None, None),
    ];
    let report = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        report.resolved[2].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report.resolved[2].triggered_reprint_reason,
        Some(ReprintReason::PostTieReattack)
    );
    assert_eq!(
        report.resolved[3].visibility,
        AccidentalVisibility::HiddenByContext
    );
}

#[test]
fn next_measure_natural_after_tie_end_prints_courtesy_cancel() {
    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let c_sharp_5 = SpelledPitch {
        step: DiatonicStep::C,
        octave: 5,
        accidental: Accidental::Sharp,
    };
    let c_nat_5 = SpelledPitch {
        step: DiatonicStep::C,
        octave: 5,
        accidental: Accidental::Natural,
    };
    let events = vec![
        make_event(1, 1, c_sharp_5, TieContinuation::Start, Some(31)),
        make_event(2, 2, c_sharp_5, TieContinuation::Stop, Some(31)),
        make_event(3, 3, c_nat_5, TieContinuation::None, None),
    ];
    let report = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        report.resolved[2].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report.resolved[2].triggered_reprint_reason,
        Some(ReprintReason::NextMeasureReset)
    );
    assert!(report.resolved[2].requires_natural_cancel);
}

#[test]
fn repeat_barline_clef_and_key_signature_cancel_active_tie_carry() {
    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let b_flat_4 = SpelledPitch {
        step: DiatonicStep::B,
        octave: 4,
        accidental: Accidental::Flat,
    };

    let mut ev_repeat = make_event(2, 2, b_flat_4, TieContinuation::Stop, Some(40));
    ev_repeat.barline_before = BarlineKind::RepeatStart;

    let mut ev_clef = make_event(4, 4, b_flat_4, TieContinuation::Stop, Some(41));
    ev_clef.clef_changed_before = true;

    let mut ev_key = make_event(6, 6, b_flat_4, TieContinuation::Stop, Some(42));
    ev_key.key_sig_before = Some(KeySignature { fifths: 1 });

    let events = vec![
        make_event(1, 1, b_flat_4, TieContinuation::Start, Some(40)),
        ev_repeat,
        make_event(3, 3, b_flat_4, TieContinuation::Start, Some(41)),
        ev_clef,
        make_event(5, 5, b_flat_4, TieContinuation::Start, Some(42)),
        ev_key,
    ];
    let report = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(
        report.resolved[1].interruption,
        InterruptionKind::RepeatBarlineCut
    );
    assert_eq!(
        report.resolved[3].interruption,
        InterruptionKind::ClefChange
    );
    assert_eq!(
        report.resolved[5].interruption,
        InterruptionKind::KeySignatureChange
    );
    assert_eq!(report.summary.cancellations, 3);
    assert_eq!(report.interrupted_chains.len(), 3);
}

#[test]
fn pitch_mismatch_rest_and_chain_id_mismatch_interrupt_cleanly() {
    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let g_sharp_4 = SpelledPitch {
        step: DiatonicStep::G,
        octave: 4,
        accidental: Accidental::Sharp,
    };
    let g_nat_4 = SpelledPitch {
        step: DiatonicStep::G,
        octave: 4,
        accidental: Accidental::Natural,
    };
    let mut rest_ev = make_event(5, 3, g_sharp_4, TieContinuation::None, Some(51));
    rest_ev.is_rest = true;

    let events = vec![
        make_event(1, 1, g_sharp_4, TieContinuation::Start, Some(50)),
        make_event(2, 2, g_nat_4, TieContinuation::Stop, Some(50)),
        make_event(3, 2, g_sharp_4, TieContinuation::Start, Some(51)),
        rest_ev,
        make_event(6, 4, g_sharp_4, TieContinuation::Stop, Some(51)),
        make_event(7, 4, g_sharp_4, TieContinuation::Start, Some(52)),
        make_event(8, 5, g_sharp_4, TieContinuation::Stop, Some(53)),
    ];
    let report = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(
        report.resolved[1].interruption,
        InterruptionKind::PitchMismatch
    );
    assert!(report.resolved[1].requires_natural_cancel);
    assert_eq!(
        report.resolved[3].interruption,
        InterruptionKind::MissingTieOrigin
    );
    assert_eq!(
        report.resolved[5].interruption,
        InterruptionKind::ChainIdMismatch
    );
    assert!(report.interrupted_chains.contains(&50));
    assert!(report.interrupted_chains.contains(&51));
    assert!(report.interrupted_chains.contains(&52));
    assert!(report.interrupted_chains.contains(&53));
}

#[test]
fn validation_rejects_invalid_inputs_with_simplified_chinese_messages() {
    let mut bad_cfg = default_carry_rule_config();
    bad_cfg.max_chain_span_measures = 0;
    let err = TieChainAccidentalCarryEngine::new(bad_cfg, KeySignature { fifths: 0 }).err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.message_zh().contains("跨度"));
    }

    let ks_err = KeySignature::new(9).err();
    assert!(ks_err.is_some());
    if let Some(e) = ks_err {
        assert!(e.message_zh().contains("调号"));
    }

    let engine = match TieChainAccidentalCarryEngine::new(
        default_carry_rule_config(),
        KeySignature { fifths: 0 },
    ) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let c4 = SpelledPitch {
        step: DiatonicStep::C,
        octave: 4,
        accidental: Accidental::Natural,
    };
    let dup_events = vec![
        make_event(99, 1, c4, TieContinuation::None, None),
        make_event(99, 2, c4, TieContinuation::None, None),
    ];
    let dup_err = engine.evaluate(&dup_events).err();
    assert!(dup_err.is_some());
    if let Some(e) = dup_err {
        assert!(e.message_zh().contains("重复"));
    }

    let unsorted_events = vec![
        make_event(1, 3, c4, TieContinuation::None, None),
        make_event(2, 2, c4, TieContinuation::None, None),
    ];
    let unsorted_err = engine.evaluate(&unsorted_events).err();
    assert!(unsorted_err.is_some());
    if let Some(e) = unsorted_err {
        assert!(e.message_zh().contains("排序"));
    }
}

#[test]
fn fingerprint_is_deterministic_and_span_limit_triggers_interruption() {
    let mut cfg = default_carry_rule_config();
    cfg.max_chain_span_measures = 2;
    let engine = match TieChainAccidentalCarryEngine::new(cfg, KeySignature { fifths: -2 }) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let e_nat_4 = SpelledPitch {
        step: DiatonicStep::E,
        octave: 4,
        accidental: Accidental::Natural,
    };
    let events = vec![
        make_event(1, 1, e_nat_4, TieContinuation::Start, Some(60)),
        make_event(2, 2, e_nat_4, TieContinuation::Continue, Some(60)),
        make_event(3, 5, e_nat_4, TieContinuation::Stop, Some(60)),
    ];
    let r1 = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let r2 = match engine.evaluate(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        r1.summary.fingerprint_fnv1a64,
        r2.summary.fingerprint_fnv1a64
    );
    assert_eq!(
        r1.resolved[0].visibility,
        AccidentalVisibility::PrintedStandard
    );
    assert_eq!(
        r1.resolved[1].visibility,
        AccidentalVisibility::HiddenCarriedByTie
    );
    assert_eq!(
        r1.resolved[2].interruption,
        InterruptionKind::SpanLimitExceeded
    );
}
