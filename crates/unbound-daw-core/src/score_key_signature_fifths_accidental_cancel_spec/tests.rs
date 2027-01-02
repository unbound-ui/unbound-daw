use super::{
    AccidentalKind, CancellationPlacement, CancellationPolicy, ClefKind, ClefSpec, DiatonicStep,
    KeyMode, KeySigCancelError, KeySignatureSpacingConfig, KeySignatureSpec, ModulationEvent,
    WrittenNoteRef, audit_modulation_sequence, build_key_signature_layout,
    plan_modulation_cancellation, resolve_courtesy_accidentals, validate_fifths,
};

#[test]
fn validates_fifths_range() {
    assert!(validate_fifths(-7).is_ok());
    assert!(validate_fifths(0).is_ok());
    assert!(validate_fifths(7).is_ok());
    assert_eq!(
        validate_fifths(-8),
        Err(KeySigCancelError::InvalidFifths { value: -8 })
    );
    assert_eq!(
        validate_fifths(8),
        Err(KeySigCancelError::InvalidFifths { value: 8 })
    );
}

#[test]
fn treble_and_bass_sharp_flat_positions_follow_circle_of_fifths() {
    let spacing = KeySignatureSpacingConfig::default();
    let treble = ClefSpec {
        clef: ClefKind::Treble,
        octave_shift: 0,
    };
    let bass = ClefSpec {
        clef: ClefKind::Bass,
        octave_shift: 0,
    };
    let alto = ClefSpec {
        clef: ClefKind::Alto,
        octave_shift: 0,
    };
    let tenor = ClefSpec {
        clef: ClefKind::Tenor,
        octave_shift: 0,
    };

    let t_sharps = build_key_signature_layout(treble, 7, spacing);
    assert!(t_sharps.is_ok());
    if let Ok(layout) = t_sharps {
        let steps: Vec<DiatonicStep> = layout.slots.iter().map(|s| s.step).collect();
        let pos: Vec<i8> = layout.slots.iter().map(|s| s.staff_position).collect();
        assert_eq!(
            steps,
            vec![
                DiatonicStep::F,
                DiatonicStep::C,
                DiatonicStep::G,
                DiatonicStep::D,
                DiatonicStep::A,
                DiatonicStep::E,
                DiatonicStep::B,
            ]
        );
        assert_eq!(pos, vec![8, 5, 9, 6, 3, 7, 4]);
    }

    let b_flats = build_key_signature_layout(bass, -7, spacing);
    assert!(b_flats.is_ok());
    if let Ok(layout) = b_flats {
        let pos: Vec<i8> = layout.slots.iter().map(|s| s.staff_position).collect();
        assert_eq!(pos, vec![2, 5, 1, 4, 0, 3, -1]);
    }

    let a_sharps = build_key_signature_layout(alto, 3, spacing);
    assert!(a_sharps.is_ok());
    if let Ok(layout) = a_sharps {
        let pos: Vec<i8> = layout.slots.iter().map(|s| s.staff_position).collect();
        assert_eq!(pos, vec![7, 4, 8]);
    }

    let tn_sharps = build_key_signature_layout(tenor, 2, spacing);
    assert!(tn_sharps.is_ok());
    if let Ok(layout) = tn_sharps {
        let pos: Vec<i8> = layout.slots.iter().map(|s| s.staff_position).collect();
        assert_eq!(pos, vec![2, 6]);
    }
}

#[test]
fn clef_octave_shift_checks_midi_bounds_and_sounding_pitch() {
    assert_eq!(
        ClefSpec::new(ClefKind::Treble, -3),
        Err(KeySigCancelError::InvalidOctaveShift { shift: -3 })
    );
    let clef_8vb = ClefSpec::new(ClefKind::Treble, -1);
    assert!(clef_8vb.is_ok());
    if let Ok(clef) = clef_8vb {
        assert_eq!(
            clef.written_to_sounding_midi(DiatonicStep::C, 4, AccidentalKind::Natural),
            Ok(48)
        );
        assert_eq!(clef.staff_position_for_written(DiatonicStep::E, 4), 0);
        assert_eq!(clef.sounding_diatonic_index(DiatonicStep::C, 4), 21);
        assert!(
            clef.written_to_sounding_midi(DiatonicStep::C, -1, AccidentalKind::Natural)
                .is_err()
        );
    }
}

#[test]
fn modulation_cancellation_handles_same_sign_opposing_and_c_major() {
    let spacing = KeySignatureSpacingConfig::default();
    let treble = ClefSpec {
        clef: ClefKind::Treble,
        octave_shift: 0,
    };

    let reduce_sharps = plan_modulation_cancellation(
        treble,
        ModulationEvent {
            measure_number: 8,
            from_fifths: 4,
            to_fifths: 1,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
        CancellationPolicy::CancelOpposingAndRemoved,
        spacing,
    );
    assert!(reduce_sharps.is_ok());
    if let Ok(plan) = reduce_sharps {
        let cancel_steps: Vec<DiatonicStep> = plan.cancel_slots.iter().map(|s| s.step).collect();
        assert_eq!(
            cancel_steps,
            vec![DiatonicStep::C, DiatonicStep::G, DiatonicStep::D]
        );
        assert_eq!(plan.new_key_slots.len(), 1);
        assert!(!plan.courtesy_at_prev_system_end);
        assert!(plan.gap_sp > 0.0);
    }

    let opposing = plan_modulation_cancellation(
        treble,
        ModulationEvent {
            measure_number: 16,
            from_fifths: 2,
            to_fifths: -3,
            is_system_start: true,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
        CancellationPolicy::CancelOpposingAndRemoved,
        spacing,
    );
    assert!(opposing.is_ok());
    if let Ok(plan) = opposing {
        assert_eq!(plan.cancel_slots.len(), 2);
        assert_eq!(plan.new_key_slots.len(), 3);
        assert!(plan.courtesy_at_prev_system_end);
    }

    let to_c = plan_modulation_cancellation(
        treble,
        ModulationEvent {
            measure_number: 24,
            from_fifths: -4,
            to_fifths: 0,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::BeforeBarline,
        },
        CancellationPolicy::CancelToC,
        spacing,
    );
    assert!(to_c.is_ok());
    if let Ok(plan) = to_c {
        assert_eq!(plan.cancel_slots.len(), 4);
        assert_eq!(plan.new_key_slots.len(), 0);
        assert_eq!(plan.gap_sp, 0.0);
    }
}

#[test]
fn courtesy_accidentals_emit_once_per_canceled_step() {
    let from_key = KeySignatureSpec {
        fifths: 3,
        mode: KeyMode::Major,
    };
    let to_key = KeySignatureSpec {
        fifths: 0,
        mode: KeyMode::Major,
    };
    let notes = [
        WrittenNoteRef {
            note_index: 0,
            step: DiatonicStep::F,
            octave: 4,
            written_accidental: AccidentalKind::Natural,
        },
        WrittenNoteRef {
            note_index: 1,
            step: DiatonicStep::F,
            octave: 5,
            written_accidental: AccidentalKind::Natural,
        },
        WrittenNoteRef {
            note_index: 2,
            step: DiatonicStep::G,
            octave: 4,
            written_accidental: AccidentalKind::Sharp,
        },
        WrittenNoteRef {
            note_index: 3,
            step: DiatonicStep::C,
            octave: 5,
            written_accidental: AccidentalKind::Natural,
        },
    ];

    let hints = resolve_courtesy_accidentals(from_key, to_key, &notes, true);
    assert!(hints.is_ok());
    if let Ok(list) = hints {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].note_index, 0);
        assert_eq!(list[0].step, DiatonicStep::F);
        assert!(list[0].parenthesized);
        assert_eq!(list[1].note_index, 3);
        assert_eq!(list[1].step, DiatonicStep::C);
    }
}

#[test]
fn enharmonic_pair_and_sequence_audit_work_deterministically() {
    let b_major = KeySignatureSpec {
        fifths: 5,
        mode: KeyMode::Major,
    };
    let cb_major = KeySignatureSpec {
        fifths: -7,
        mode: KeyMode::Major,
    };
    let f_major = KeySignatureSpec {
        fifths: -1,
        mode: KeyMode::Major,
    };
    assert!(b_major.is_enharmonic_with(cb_major));
    assert!(!b_major.is_enharmonic_with(f_major));

    let treble = ClefSpec {
        clef: ClefKind::Treble,
        octave_shift: 0,
    };
    let spacing = KeySignatureSpacingConfig::default();
    let events = [
        ModulationEvent {
            measure_number: 5,
            from_fifths: 0,
            to_fifths: 3,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
        ModulationEvent {
            measure_number: 9,
            from_fifths: 3,
            to_fifths: -2,
            is_system_start: true,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
    ];

    let audit = audit_modulation_sequence(
        treble,
        &events,
        CancellationPolicy::CancelOpposingAndRemoved,
        spacing,
    );
    assert!(audit.is_ok());
    if let Ok(report) = audit {
        assert_eq!(report.transition_count, 2);
        assert_eq!(report.total_cancel_glyphs, 3);
        assert_eq!(report.total_new_key_glyphs, 5);
        assert_eq!(report.system_end_courtesy_count, 1);
        assert_eq!(
            report.affected_steps_histogram.get(&DiatonicStep::F),
            Some(&2)
        );
    }

    let dup_err = plan_modulation_cancellation(
        treble,
        ModulationEvent {
            measure_number: 12,
            from_fifths: 2,
            to_fifths: 2,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
        CancellationPolicy::CancelOpposingAndRemoved,
        spacing,
    );
    assert_eq!(
        dup_err,
        Err(KeySigCancelError::DuplicateKeyTransition {
            measure_number: 12,
            fifths: 2
        })
    );
    if let Err(err) = dup_err {
        let msg = format!("{}", err);
        assert!(msg.contains("转调前后调号相同"));
    }
}

#[test]
fn rejects_invalid_spacing_and_non_increasing_measures() {
    let treble = ClefSpec {
        clef: ClefKind::Treble,
        octave_shift: 0,
    };
    let bad_spacing = KeySignatureSpacingConfig {
        sharp_step_sp: 0.0,
        ..KeySignatureSpacingConfig::default()
    };
    assert!(build_key_signature_layout(treble, 1, bad_spacing).is_err());

    let bad_gap = KeySignatureSpacingConfig {
        cancel_gap_sp: -0.1,
        ..KeySignatureSpacingConfig::default()
    };
    assert!(bad_gap.validate().is_err());

    let events = [
        ModulationEvent {
            measure_number: 10,
            from_fifths: 0,
            to_fifths: 1,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
        ModulationEvent {
            measure_number: 10,
            from_fifths: 1,
            to_fifths: 2,
            is_system_start: false,
            force_restate: false,
            placement: CancellationPlacement::AfterBarline,
        },
    ];
    assert_eq!(
        audit_modulation_sequence(
            treble,
            &events,
            CancellationPolicy::CancelOpposingAndRemoved,
            KeySignatureSpacingConfig::default(),
        ),
        Err(KeySigCancelError::NonIncreasingMeasureOrder {
            previous: 10,
            current: 10
        })
    );
    assert_eq!(
        audit_modulation_sequence(
            treble,
            &[],
            CancellationPolicy::CancelOpposingAndRemoved,
            KeySignatureSpacingConfig::default(),
        ),
        Err(KeySigCancelError::EmptyCancellationSequence)
    );
    assert_eq!(DiatonicStep::from_index(0), Some(DiatonicStep::C));
    assert_eq!(DiatonicStep::from_index(7), None);
}
