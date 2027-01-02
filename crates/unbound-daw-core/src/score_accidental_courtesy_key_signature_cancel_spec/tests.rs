use super::{
    AccidentalAlter, AccidentalDisplayKind, AccidentalPolicyConfig, AccidentalReason,
    AccidentalScopeResolver, AccidentalScopeRule, AccidentalSpecError, CourtesyStyle, DiatonicStep,
    KeySignature, KeySignatureCancelPolicy, KeySignatureChange, ScoreNoteEvent, WrittenPitch,
    resolve_key_signature_transition,
};

fn pitch(step: DiatonicStep, octave: i8) -> WrittenPitch {
    match WrittenPitch::new(step, octave) {
        Ok(p) => p,
        Err(_) => WrittenPitch {
            step: DiatonicStep::C,
            octave: 4,
        },
    }
}

fn key(fifths: i8) -> KeySignature {
    match KeySignature::new(fifths) {
        Ok(k) => k,
        Err(_) => KeySignature::c_major(),
    }
}

fn make_resolver(
    config: AccidentalPolicyConfig,
) -> Result<AccidentalScopeResolver, AccidentalSpecError> {
    AccidentalScopeResolver::new(config)
}

#[test]
fn key_signature_validation_and_step_alter() {
    assert!(KeySignature::new(-8).is_err());
    assert!(KeySignature::new(8).is_err());
    let d_major = key(2);
    assert_eq!(
        d_major.alter_for_step(DiatonicStep::F),
        AccidentalAlter::Sharp
    );
    assert_eq!(
        d_major.alter_for_step(DiatonicStep::C),
        AccidentalAlter::Sharp
    );
    assert_eq!(
        d_major.alter_for_step(DiatonicStep::G),
        AccidentalAlter::Natural
    );
    let eb_major = key(-3);
    assert_eq!(
        eb_major.alter_for_step(DiatonicStep::B),
        AccidentalAlter::Flat
    );
    assert_eq!(
        eb_major.alter_for_step(DiatonicStep::E),
        AccidentalAlter::Flat
    );
    assert_eq!(
        eb_major.alter_for_step(DiatonicStep::A),
        AccidentalAlter::Flat
    );
    assert_eq!(
        eb_major.alter_for_step(DiatonicStep::D),
        AccidentalAlter::Natural
    );
}

#[test]
fn measure_accidental_persists_then_resets_at_barline() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let c4 = pitch(DiatonicStep::C, 4);
    let events = vec![
        ScoreNoteEvent::simple(1, 0, 0, 0, 0, c4, AccidentalAlter::Sharp),
        ScoreNoteEvent::simple(2, 0, 480, 0, 0, c4, AccidentalAlter::Sharp),
        ScoreNoteEvent::simple(3, 1, 0, 0, 0, c4, AccidentalAlter::Natural),
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    let r1 = report.find_note(1);
    assert!(matches!(
        r1.map(|r| r.display),
        Some(AccidentalDisplayKind::Explicit(AccidentalAlter::Sharp))
    ));
    assert_eq!(
        r1.map(|r| r.reason),
        Some(AccidentalReason::KeySignatureOverride)
    );

    let r2 = report.find_note(2);
    assert_eq!(r2.map(|r| r.display), Some(AccidentalDisplayKind::None));
    assert_eq!(
        r2.map(|r| r.reason),
        Some(AccidentalReason::MatchesActiveState)
    );

    let r3 = report.find_note(3);
    assert_eq!(
        r3.map(|r| r.display),
        Some(AccidentalDisplayKind::Courtesy(
            AccidentalAlter::Natural,
            CourtesyStyle::Parenthesized
        ))
    );
    assert_eq!(
        r3.map(|r| r.reason),
        Some(AccidentalReason::CourtesyNextMeasure)
    );
    assert_eq!(report.explicit_count, 1);
    assert_eq!(report.suppressed_count, 1);
    assert_eq!(report.courtesy_count, 1);
}

#[test]
fn double_accidental_cancel_uses_natural_prefix_when_enabled() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let f4 = pitch(DiatonicStep::F, 4);
    let events = vec![
        ScoreNoteEvent::simple(1, 0, 0, 0, 0, f4, AccidentalAlter::DoubleSharp),
        ScoreNoteEvent::simple(2, 0, 480, 0, 0, f4, AccidentalAlter::Sharp),
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    let r2 = report.find_note(2);
    assert_eq!(
        r2.map(|r| r.display),
        Some(AccidentalDisplayKind::CancelDoubleToSingle {
            target: AccidentalAlter::Sharp
        })
    );
    assert_eq!(
        r2.map(|r| r.reason),
        Some(AccidentalReason::DoubleAccidentalCancelled)
    );
    assert_eq!(r2.map(|r| r.needs_double_cancel_natural), Some(true));
    assert_eq!(report.double_cancel_count, 1);
}

#[test]
fn octave_conflict_triggers_courtesy_accidental() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let events = vec![
        ScoreNoteEvent::simple(
            1,
            0,
            0,
            0,
            0,
            pitch(DiatonicStep::G, 4),
            AccidentalAlter::Sharp,
        ),
        ScoreNoteEvent::simple(
            2,
            0,
            480,
            0,
            0,
            pitch(DiatonicStep::G, 5),
            AccidentalAlter::Natural,
        ),
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    let r2 = report.find_note(2);
    assert_eq!(
        r2.map(|r| r.display),
        Some(AccidentalDisplayKind::Courtesy(
            AccidentalAlter::Natural,
            CourtesyStyle::Parenthesized
        ))
    );
    assert_eq!(
        r2.map(|r| r.reason),
        Some(AccidentalReason::CourtesyOctaveConflict)
    );
}

#[test]
fn cross_voice_same_pitch_triggers_courtesy_reminder() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let e4 = pitch(DiatonicStep::E, 4);
    let events = vec![
        ScoreNoteEvent::simple(1, 0, 0, 0, 0, e4, AccidentalAlter::Flat),
        ScoreNoteEvent::simple(2, 0, 480, 0, 1, e4, AccidentalAlter::Flat),
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    let r2 = report.find_note(2);
    assert_eq!(
        r2.map(|r| r.display),
        Some(AccidentalDisplayKind::Courtesy(
            AccidentalAlter::Flat,
            CourtesyStyle::Parenthesized
        ))
    );
    assert_eq!(
        r2.map(|r| r.reason),
        Some(AccidentalReason::CourtesyCrossVoice)
    );
}

#[test]
fn tied_continuation_suppresses_across_barline_and_restates_on_system_break() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let d4 = pitch(DiatonicStep::D, 4);
    let mut e2 = ScoreNoteEvent::simple(2, 1, 0, 0, 0, d4, AccidentalAlter::Sharp);
    e2.system_index = 0;
    e2.is_tied_continuation = true;

    let mut e3 = ScoreNoteEvent::simple(3, 2, 0, 0, 0, d4, AccidentalAlter::Sharp);
    e3.system_index = 1;
    e3.is_tied_continuation = true;

    let events = vec![
        ScoreNoteEvent::simple(1, 0, 960, 0, 0, d4, AccidentalAlter::Sharp),
        e2,
        e3,
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    assert_eq!(
        report.find_note(2).map(|r| r.reason),
        Some(AccidentalReason::TieSuppressed)
    );
    assert_eq!(
        report.find_note(2).map(|r| r.display),
        Some(AccidentalDisplayKind::None)
    );
    assert_eq!(
        report.find_note(3).map(|r| r.reason),
        Some(AccidentalReason::TieSystemBreakRestate)
    );
    assert_eq!(
        report.find_note(3).map(|r| r.display),
        Some(AccidentalDisplayKind::Explicit(AccidentalAlter::Sharp))
    );
}

#[test]
fn key_signature_transition_cancels_previous_accidentals() {
    let trans_to_c = resolve_key_signature_transition(
        4,
        0,
        key(3),
        KeySignature::c_major(),
        KeySignatureCancelPolicy::NaturalBeforeNewSignature,
    );
    assert_eq!(trans_to_c.cancel_glyphs.len(), 3);
    assert!(trans_to_c.new_signature_glyphs.is_empty());

    let trans_sharp_to_flat = resolve_key_signature_transition(
        8,
        0,
        key(2),
        key(-2),
        KeySignatureCancelPolicy::NaturalBeforeNewSignature,
    );
    assert_eq!(trans_sharp_to_flat.cancel_glyphs.len(), 2);
    assert_eq!(trans_sharp_to_flat.new_signature_glyphs.len(), 2);

    let trans_no_cancel =
        resolve_key_signature_transition(8, 0, key(2), key(-2), KeySignatureCancelPolicy::NoCancel);
    assert!(trans_no_cancel.cancel_glyphs.is_empty());
}

#[test]
fn strict_single_note_scope_restates_repeated_accidental() {
    let config = AccidentalPolicyConfig {
        scope_rule: AccidentalScopeRule::StrictSingleNote,
        ..AccidentalPolicyConfig::default()
    };
    let resolver = make_resolver(config);
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let c4 = pitch(DiatonicStep::C, 4);
    let events = vec![
        ScoreNoteEvent::simple(1, 0, 0, 0, 0, c4, AccidentalAlter::Sharp),
        ScoreNoteEvent::simple(2, 0, 240, 0, 0, c4, AccidentalAlter::Sharp),
    ];

    let report = resolver.resolve(&events, &[]);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    assert_eq!(
        report.find_note(1).map(|r| r.reason),
        Some(AccidentalReason::StrictSingleNoteRule)
    );
    assert_eq!(
        report.find_note(2).map(|r| r.reason),
        Some(AccidentalReason::StrictSingleNoteRule)
    );
}

#[test]
fn rejects_conflicting_manual_override_and_duplicate_id() {
    let resolver = make_resolver(AccidentalPolicyConfig::default());
    assert!(resolver.is_ok());
    let Ok(resolver) = resolver else { return };

    let mut bad = ScoreNoteEvent::simple(
        10,
        0,
        0,
        0,
        0,
        pitch(DiatonicStep::C, 4),
        AccidentalAlter::Sharp,
    );
    bad.force_explicit = true;
    bad.force_suppress = true;
    assert!(matches!(
        resolver.resolve(&[bad], &[]),
        Err(AccidentalSpecError::ConflictingManualOverride { event_id: 10 })
    ));

    let dup_a = ScoreNoteEvent::simple(
        7,
        0,
        0,
        0,
        0,
        pitch(DiatonicStep::C, 4),
        AccidentalAlter::Natural,
    );
    let dup_b = ScoreNoteEvent::simple(
        7,
        0,
        480,
        0,
        0,
        pitch(DiatonicStep::D, 4),
        AccidentalAlter::Natural,
    );
    assert!(matches!(
        resolver.resolve(&[dup_a, dup_b], &[]),
        Err(AccidentalSpecError::DuplicateEventId { event_id: 7 })
    ));

    let err_msg = AccidentalSpecError::InvalidKeySignatureFifths { fifths: 9 }.to_string();
    assert!(err_msg.contains("调号升降数越界"));
}

#[test]
fn key_change_mid_score_updates_active_key_and_records_transition() {
    let mut resolver = match make_resolver(AccidentalPolicyConfig::default()) {
        Ok(r) => r,
        Err(_) => return,
    };
    resolver.set_initial_key(0, key(1));

    let f4 = pitch(DiatonicStep::F, 4);
    let events = vec![
        ScoreNoteEvent::simple(1, 0, 0, 0, 0, f4, AccidentalAlter::Sharp),
        ScoreNoteEvent::simple(2, 1, 0, 0, 0, f4, AccidentalAlter::Natural),
    ];
    let changes = vec![KeySignatureChange {
        measure_index: 1,
        staff_id: 0,
        new_key: KeySignature::c_major(),
    }];

    let report = resolver.resolve(&events, &changes);
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    assert_eq!(
        report.find_note(1).map(|r| r.display),
        Some(AccidentalDisplayKind::None)
    );
    assert_eq!(report.key_transitions.len(), 1);
    assert_eq!(report.key_transitions[0].previous_key.fifths(), 1);
    assert_eq!(report.key_transitions[0].new_key.fifths(), 0);
    assert_eq!(report.key_transitions[0].cancel_glyphs.len(), 1);
}
