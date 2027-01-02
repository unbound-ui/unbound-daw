use super::*;

fn sample_measure(is_system_end: bool, next_clef: Option<ClefKind>) -> MeasureGeometry {
    MeasureGeometry {
        measure_index: 1,
        measure_ticks: 1920,
        start_barline_x_sp: 0.0,
        end_barline_x_sp: 28.0,
        is_system_end,
        next_system_start_clef: next_clef,
    }
}

#[test]
fn config_validation_rejects_out_of_range_scale_ratio() {
    let mut cfg = ClefShiftConfig::standard();
    cfg.mid_measure_scale_ratio = 0.95;
    let err = match cfg.validate() {
        Ok(()) => return,
        Err(e) => e,
    };
    assert!(err.to_string().contains("谱号缩放比例"));

    let mut cfg2 = ClefShiftConfig::standard();
    cfg2.staff_space_mm = 0.0;
    let err2 = match cfg2.validate() {
        Ok(()) => return,
        Err(e) => e,
    };
    assert!(err2.to_string().contains("staff_space_mm"));
}

#[test]
fn pitch_mapping_and_ledger_lines_across_clefs() {
    let middle_c = WrittenPitch {
        letter: DiatonicLetter::C,
        octave: 4,
    };
    let treble = map_pitch_to_staff(middle_c, ClefKind::Treble, MiddleLineStemPolicy::Down);
    assert_eq!(treble.staff_pos, -2);
    assert_eq!(treble.ledger_line_count, 1);
    assert_eq!(treble.ledger_direction, LedgerDirection::Below);
    assert_eq!(treble.stem_direction_hint, StemDirection::Up);

    let alto = map_pitch_to_staff(middle_c, ClefKind::Alto, MiddleLineStemPolicy::Down);
    assert_eq!(alto.staff_pos, 4);
    assert_eq!(alto.ledger_line_count, 0);
    assert_eq!(alto.ledger_direction, LedgerDirection::None);
    assert_eq!(alto.stem_direction_hint, StemDirection::Down);

    let tenor = map_pitch_to_staff(middle_c, ClefKind::Tenor, MiddleLineStemPolicy::Down);
    assert_eq!(tenor.staff_pos, 6);
    assert_eq!(tenor.ledger_line_count, 0);
    assert_eq!(tenor.stem_direction_hint, StemDirection::Down);

    let bass = map_pitch_to_staff(middle_c, ClefKind::Bass, MiddleLineStemPolicy::Down);
    assert_eq!(bass.staff_pos, 10);
    assert_eq!(bass.ledger_line_count, 1);
    assert_eq!(bass.ledger_direction, LedgerDirection::Above);
    assert_eq!(bass.stem_direction_hint, StemDirection::Down);

    let shift = compute_clef_pitch_shift(
        middle_c,
        ClefKind::Treble,
        ClefKind::Bass,
        MiddleLineStemPolicy::Down,
    );
    assert_eq!(shift.before_staff_pos, -2);
    assert_eq!(shift.after_staff_pos, 10);
    assert_eq!(shift.staff_pos_delta, 12);
    assert_eq!(shift.sounding_octave_delta, 0);
}

#[test]
fn octave_transposing_clefs_shift_sounding_pitch_and_midi() {
    let c4 = WrittenPitch {
        letter: DiatonicLetter::C,
        octave: 4,
    };
    let treble_midi = match c4.to_midi_note(Accidental::Natural, ClefKind::Treble) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let treble_8vb_midi = match c4.to_midi_note(Accidental::Natural, ClefKind::Treble8vb) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let treble_8va_midi = match c4.to_midi_note(Accidental::Natural, ClefKind::Treble8va) {
        Ok(m) => m,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(treble_midi, 60);
    assert_eq!(treble_8vb_midi, 48);
    assert_eq!(treble_8va_midi, 72);

    let shift = compute_clef_pitch_shift(
        c4,
        ClefKind::Treble,
        ClefKind::Treble8vb,
        MiddleLineStemPolicy::Down,
    );
    assert_eq!(shift.staff_pos_delta, 0);
    assert_eq!(shift.sounding_octave_delta, -1);
}

#[test]
fn mid_measure_clef_anchoring_scales_and_handles_collision_shift() {
    let cfg = ClefShiftConfig::standard();
    let geom = sample_measure(false, None);
    let changes = vec![ClefChangeEvent {
        tick: 480,
        target_clef: ClefKind::Bass,
        has_preceding_grace: true,
        force_courtesy_key_sig_check: true,
    }];
    let notes = vec![
        NoteEvent {
            note_id: 1,
            tick: 240,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::G,
                octave: 4,
            },
            requested_accidental: Accidental::Natural,
            is_tie_continuation: false,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 2.2,
        },
        NoteEvent {
            note_id: 2,
            tick: 480,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::F,
                octave: 3,
            },
            requested_accidental: Accidental::Natural,
            is_tie_continuation: false,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 0.0,
        },
    ];

    let placed = match anchor_mid_measure_clefs(&geom, ClefKind::Treble, &changes, &notes, &cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(placed.len(), 1);
    let p = &placed[0];
    assert!((p.scale_ratio - cfg.mid_measure_scale_ratio).abs() < 1e-6);
    assert!(p.anchored_before_grace);
    assert!(p.collision_shift_sp > 0.0);
    assert!(!p.is_at_measure_start);
    assert!(p.anchor_x_sp >= geom.nominal_x_for_tick(240) + 2.2 + cfg.pre_clef_padding_sp - 1e-6);
}

#[test]
fn cross_clef_accidental_continuation_cautionary_and_reset_policies() {
    let geom = sample_measure(false, None);
    let key = KeySignature { fifths: 0 };
    let changes = vec![ClefChangeEvent {
        tick: 960,
        target_clef: ClefKind::Alto,
        has_preceding_grace: false,
        force_courtesy_key_sig_check: false,
    }];
    let notes = vec![
        NoteEvent {
            note_id: 10,
            tick: 0,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::F,
                octave: 4,
            },
            requested_accidental: Accidental::Sharp,
            is_tie_continuation: false,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 0.0,
        },
        NoteEvent {
            note_id: 11,
            tick: 960,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::F,
                octave: 4,
            },
            requested_accidental: Accidental::Sharp,
            is_tie_continuation: false,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 0.0,
        },
    ];

    let mut cfg_cautionary = ClefShiftConfig::standard();
    cfg_cautionary.cross_clef_accidental_policy =
        CrossClefAccidentalPolicy::ContinueWithCautionaryOnClefChange;
    let rep1 = match layout_measure_with_clef_changes(
        &geom,
        ClefKind::Treble,
        key,
        &changes,
        &notes,
        &cfg_cautionary,
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(rep1.printed_accidental_count, 1);
    assert_eq!(rep1.cautionary_accidental_count, 1);
    assert_eq!(
        rep1.notes[1].accidental_display,
        AccidentalDisplay::CautionaryParenthesized(Accidental::Sharp)
    );
    assert!(rep1.notes[1].crossed_clef_change_since_last_accidental);
    assert_eq!(rep1.notes[1].mapping.staff_pos, 7);

    let mut cfg_continue = ClefShiftConfig::standard();
    cfg_continue.cross_clef_accidental_policy = CrossClefAccidentalPolicy::ContinueAcrossClef;
    let rep2 = match layout_measure_with_clef_changes(
        &geom,
        ClefKind::Treble,
        key,
        &changes,
        &notes,
        &cfg_continue,
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(rep2.printed_accidental_count, 1);
    assert_eq!(rep2.cautionary_accidental_count, 0);
    assert_eq!(
        rep2.notes[1].accidental_display,
        AccidentalDisplay::InheritedSilent(Accidental::Sharp)
    );

    let mut cfg_reset = ClefShiftConfig::standard();
    cfg_reset.cross_clef_accidental_policy = CrossClefAccidentalPolicy::ResetOnClefChange;
    let rep3 = match layout_measure_with_clef_changes(
        &geom,
        ClefKind::Treble,
        key,
        &changes,
        &notes,
        &cfg_reset,
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(rep3.printed_accidental_count, 2);
    assert_eq!(
        rep3.notes[1].accidental_display,
        AccidentalDisplay::Printed(Accidental::Sharp)
    );
}

#[test]
fn tie_continuation_suppresses_reprinted_accidental_across_clef() {
    let cfg = ClefShiftConfig::standard();
    let geom = sample_measure(false, None);
    let key = KeySignature { fifths: 0 };
    let changes = vec![ClefChangeEvent {
        tick: 960,
        target_clef: ClefKind::Tenor,
        has_preceding_grace: false,
        force_courtesy_key_sig_check: false,
    }];
    let notes = vec![
        NoteEvent {
            note_id: 1,
            tick: 0,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::C,
                octave: 4,
            },
            requested_accidental: Accidental::Sharp,
            is_tie_continuation: false,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 0.0,
        },
        NoteEvent {
            note_id: 2,
            tick: 960,
            voice: 0,
            written_pitch: WrittenPitch {
                letter: DiatonicLetter::C,
                octave: 4,
            },
            requested_accidental: Accidental::Sharp,
            is_tie_continuation: true,
            is_grace_note: false,
            has_preceding_dot_or_stem_extent_sp: 0.0,
        },
    ];
    let rep = match layout_measure_with_clef_changes(
        &geom,
        ClefKind::Treble,
        key,
        &changes,
        &notes,
        &cfg,
    ) {
        Ok(r) => r,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        rep.notes[1].accidental_display,
        AccidentalDisplay::SuppressedByTie(Accidental::Sharp)
    );
}

#[test]
fn courtesy_clef_and_key_signature_relayout_validation() {
    let cfg = ClefShiftConfig::standard();
    let geom_end = sample_measure(true, Some(ClefKind::Bass));
    let courtesy = match generate_courtesy_clef(&geom_end, ClefKind::Treble, &cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(courtesy.is_some());
    if let Some(c) = courtesy {
        assert_eq!(c.clef, ClefKind::Bass);
        assert!(c.anchor_x_sp < geom_end.end_barline_x_sp);
        assert!((c.scale_ratio - cfg.courtesy_scale_ratio).abs() < 1e-6);
    }

    let same = match generate_courtesy_clef(&geom_end, ClefKind::Bass, &cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(same.is_none());

    let geom_mid = sample_measure(false, Some(ClefKind::Bass));
    let mid_none = match generate_courtesy_clef(&geom_mid, ClefKind::Treble, &cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(mid_none.is_none());

    let d_major = match KeySignature::new(2) {
        Ok(k) => k,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let plan =
        match build_key_sig_relayout_plan(Some(ClefKind::Treble), ClefKind::Bass, d_major, &cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
    assert!(plan.needs_relayout);
    assert!(plan.all_within_bounds);
    assert_eq!(plan.glyphs.len(), 2);
    assert_eq!(plan.glyphs[0].staff_pos, 6);
    assert_eq!(plan.glyphs[1].staff_pos, 3);
    assert!(plan.total_width_sp > 0.0);

    let g_flat = match KeySignature::new(-6) {
        Ok(k) => k,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let plan_octave = match build_key_sig_relayout_plan(
        Some(ClefKind::Treble),
        ClefKind::Treble8vb,
        g_flat,
        &cfg,
    ) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(!plan_octave.needs_relayout);
    assert!(plan_octave.all_within_bounds);
}

#[test]
fn error_cases_return_simplified_chinese_messages() {
    let cfg = ClefShiftConfig::standard();
    let geom = sample_measure(false, None);
    let changes = vec![ClefChangeEvent {
        tick: 480,
        target_clef: ClefKind::Treble,
        has_preceding_grace: false,
        force_courtesy_key_sig_check: false,
    }];
    let err = match anchor_mid_measure_clefs(&geom, ClefKind::Treble, &changes, &[], &cfg) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("重复切换到相同谱号"));

    let dup_changes = vec![
        ClefChangeEvent {
            tick: 480,
            target_clef: ClefKind::Alto,
            has_preceding_grace: false,
            force_courtesy_key_sig_check: false,
        },
        ClefChangeEvent {
            tick: 480,
            target_clef: ClefKind::Bass,
            has_preceding_grace: false,
            force_courtesy_key_sig_check: false,
        },
    ];
    let err2 = match anchor_mid_measure_clefs(&geom, ClefKind::Treble, &dup_changes, &[], &cfg) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err2.to_string().contains("重复换谱号事件"));
}
