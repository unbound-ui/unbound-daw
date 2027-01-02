use super::{
    AccidentalKind, AccidentalReason, AuditSeverity, ClefChangeError, ClefChangeEvent,
    ClefChangeScaleConfig, ClefChangeWarningEngine, ClefKind, ClefPlacementRole, ClefSpec,
    DiatonicPitch, KeySignature, MeasureAccidentalTracker, MeasureLayoutInfo, OctaveShift,
    PitchLetter, ScoreNoteEvent, StemDirection, build_default_measure_sequence,
    compare_all_clefs_for_pitch, compute_cautionary_clearance_budget, compute_note_staff_coord,
    normalize_clef_scale_ratio, recalculate_note_across_clef_change, recommend_clef_for_pitches,
    resolve_barline_avoidance, summarize_report_zh,
};

fn pitch(letter: PitchLetter, octave: i8, accidental: AccidentalKind) -> DiatonicPitch {
    match DiatonicPitch::new(letter, octave, accidental) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{}", err);
            DiatonicPitch {
                letter: PitchLetter::C,
                octave: 4,
                accidental: AccidentalKind::Natural,
            }
        }
    }
}

fn key_sig(fifths: i8) -> KeySignature {
    match KeySignature::new(fifths) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "{}", err);
            KeySignature::c_major()
        }
    }
}

#[test]
fn clef_reference_line_mappings_match_standard_music_theory() {
    assert_eq!(ClefKind::Treble.reference_line_index(), 2);
    assert_eq!(ClefKind::Treble.reference_staff_step(), 2);
    assert_eq!(ClefKind::Treble.reference_diatonic_index(), 32);
    assert_eq!(ClefKind::Treble.bottom_line_diatonic_index(), 30);
    assert_eq!(ClefKind::Treble.top_line_diatonic_index(), 38);
    assert_eq!(ClefKind::Treble.middle_c_staff_step(), -2);

    assert_eq!(ClefKind::Bass.reference_line_index(), 4);
    assert_eq!(ClefKind::Bass.reference_staff_step(), 6);
    assert_eq!(ClefKind::Bass.reference_diatonic_index(), 24);
    assert_eq!(ClefKind::Bass.bottom_line_diatonic_index(), 18);
    assert_eq!(ClefKind::Bass.top_line_diatonic_index(), 26);
    assert_eq!(ClefKind::Bass.middle_c_staff_step(), 10);

    assert_eq!(ClefKind::Alto.reference_line_index(), 3);
    assert_eq!(ClefKind::Alto.reference_staff_step(), 4);
    assert_eq!(ClefKind::Alto.reference_diatonic_index(), 28);
    assert_eq!(ClefKind::Alto.bottom_line_diatonic_index(), 24);
    assert_eq!(ClefKind::Alto.top_line_diatonic_index(), 32);
    assert_eq!(ClefKind::Alto.middle_c_staff_step(), 4);

    assert_eq!(ClefKind::Tenor.reference_line_index(), 4);
    assert_eq!(ClefKind::Tenor.reference_staff_step(), 6);
    assert_eq!(ClefKind::Tenor.reference_diatonic_index(), 28);
    assert_eq!(ClefKind::Tenor.bottom_line_diatonic_index(), 22);
    assert_eq!(ClefKind::Tenor.top_line_diatonic_index(), 30);
    assert_eq!(ClefKind::Tenor.middle_c_staff_step(), 6);
}

#[test]
fn clef_names_and_symbol_codes_are_populated() {
    let kinds = ClefKind::all();
    assert_eq!(kinds.len(), 4);
    for kind in kinds {
        assert!(!kind.display_name().is_empty());
        assert!(!kind.symbol_code().is_empty());
        assert!(kind.base_width_sp() > 0.0);
        assert!(kind.base_height_sp() > 0.0);
    }
}

#[test]
fn octave_shift_offsets_apply_correctly() {
    let base = ClefSpec::new(ClefKind::Treble);
    let ottava_alta = ClefSpec::with_octave_shift(ClefKind::Treble, OctaveShift::OttavaAlta);
    let ottava_bassa = ClefSpec::with_octave_shift(ClefKind::Treble, OctaveShift::OttavaBassa);
    assert_eq!(
        ottava_alta.effective_bottom_line_diatonic() - base.effective_bottom_line_diatonic(),
        7
    );
    assert_eq!(
        ottava_bassa.effective_bottom_line_diatonic() - base.effective_bottom_line_diatonic(),
        -7
    );
    assert_eq!(OctaveShift::QuindicesimaAlta.semitone_offset(), 24);
    assert_eq!(OctaveShift::QuindicesimaBassa.semitone_offset(), -24);
    assert!(!OctaveShift::OttavaAlta.label().is_empty());
}

#[test]
fn diatonic_pitch_midi_round_trip() {
    let c4 = pitch(PitchLetter::C, 4, AccidentalKind::Natural);
    let midi_c4 = c4.to_midi();
    assert_eq!(midi_c4, Ok(60));
    assert_eq!(DiatonicPitch::from_midi_with_preference(60, false), Ok(c4));

    let f_sharp_4 = pitch(PitchLetter::F, 4, AccidentalKind::Sharp);
    assert_eq!(f_sharp_4.to_midi(), Ok(66));
    assert_eq!(
        DiatonicPitch::from_midi_with_preference(66, false),
        Ok(f_sharp_4)
    );

    let g_flat_4 = pitch(PitchLetter::G, 4, AccidentalKind::Flat);
    assert_eq!(g_flat_4.to_midi(), Ok(66));
    assert_eq!(
        DiatonicPitch::from_midi_with_preference(66, true),
        Ok(g_flat_4)
    );
    assert_eq!(f_sharp_4.label(), "F#4");
    assert_eq!(g_flat_4.label(), "Gb4");
    assert_eq!(c4.label(), "C4");
}

#[test]
fn invalid_pitch_and_midi_inputs_return_chinese_errors() {
    let err_oct = DiatonicPitch::new(PitchLetter::C, 12, AccidentalKind::Natural);
    assert!(matches!(
        err_oct,
        Err(ClefChangeError::InvalidOctaveValue { octave: 12 })
    ));
    if let Err(e) = err_oct {
        assert!(e.to_string().contains("八度值无效"));
    }

    let err_midi = DiatonicPitch::from_midi_with_preference(200, false);
    assert!(matches!(
        err_midi,
        Err(ClefChangeError::InvalidMidiPitch { midi: 200 })
    ));
    if let Err(e) = err_midi {
        assert!(e.to_string().contains("MIDI 音高无效"));
    }

    let err_key = KeySignature::new(9);
    assert!(matches!(
        err_key,
        Err(ClefChangeError::InvalidKeySignatureFifths { fifths: 9 })
    ));
    if let Err(e) = err_key {
        assert!(e.to_string().contains("调号升降号数量无效"));
    }
}

#[test]
fn scale_config_validation_enforces_66_to_75_percent_range() {
    let default_cfg = ClefChangeScaleConfig::default();
    assert!(default_cfg.validate().is_ok());
    assert!((default_cfg.scale_for_role(ClefPlacementRole::SystemStart) - 1.0).abs() < 1e-9);
    assert!(default_cfg.mid_measure_scale >= 0.66 && default_cfg.mid_measure_scale <= 0.75);
    assert!(default_cfg.cautionary_scale >= 0.66 && default_cfg.cautionary_scale <= 0.75);

    let mut too_small = default_cfg.clone();
    too_small.mid_measure_scale = 0.65;
    let err = too_small.validate();
    assert!(matches!(
        err,
        Err(ClefChangeError::InvalidScaleRatio { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("小节内临时谱号"));
    }

    let mut too_large = default_cfg.clone();
    too_large.cautionary_scale = 0.76;
    let err2 = too_large.validate();
    assert!(matches!(
        err2,
        Err(ClefChangeError::InvalidScaleRatio { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.to_string().contains("行尾预警谱号"));
    }

    let mut neg_gap = default_cfg.clone();
    neg_gap.barline_avoidance_sp = -0.1;
    assert!(neg_gap.validate().is_err());

    let mut nan_scale = default_cfg;
    nan_scale.mid_measure_scale = f64::NAN;
    assert!(nan_scale.validate().is_err());
}

#[test]
fn normalize_scale_ratio_clamps_into_valid_window() {
    assert!((normalize_clef_scale_ratio(0.40) - 0.66).abs() < 1e-9);
    assert!((normalize_clef_scale_ratio(0.71) - 0.71).abs() < 1e-9);
    assert!((normalize_clef_scale_ratio(0.95) - 0.75).abs() < 1e-9);
    assert!((normalize_clef_scale_ratio(f64::NAN) - 0.70).abs() < 1e-9);
}

#[test]
fn note_staff_coord_and_ledger_lines_across_clefs() {
    let cfg = ClefChangeScaleConfig::default();
    let c4 = pitch(PitchLetter::C, 4, AccidentalKind::Natural);

    let treble = compute_note_staff_coord(c4, ClefSpec::new(ClefKind::Treble), &cfg);
    assert_eq!(treble.staff_step, -2);
    assert_eq!(treble.ledger_lines_below, 1);
    assert_eq!(treble.ledger_lines_above, 0);
    assert_eq!(treble.stem_direction, StemDirection::Up);
    assert!(treble.is_on_line);

    let bass = compute_note_staff_coord(c4, ClefSpec::new(ClefKind::Bass), &cfg);
    assert_eq!(bass.staff_step, 10);
    assert_eq!(bass.ledger_lines_above, 1);
    assert_eq!(bass.ledger_lines_below, 0);
    assert_eq!(bass.stem_direction, StemDirection::Down);
    assert!(bass.is_on_line);

    let alto = compute_note_staff_coord(c4, ClefSpec::new(ClefKind::Alto), &cfg);
    assert_eq!(alto.staff_step, 4);
    assert_eq!(alto.ledger_lines_above, 0);
    assert_eq!(alto.ledger_lines_below, 0);
    assert_eq!(alto.center_offset_sp, 0.0);

    let transition = recalculate_note_across_clef_change(
        42,
        c4,
        ClefSpec::new(ClefKind::Treble),
        ClefSpec::new(ClefKind::Bass),
        &cfg,
    );
    assert_eq!(transition.step_delta, 12);
    assert!((transition.vertical_delta_sp - 6.0).abs() < 1e-9);
    assert!(transition.stem_flipped);
    assert_eq!(transition.ledger_count_delta, 0);
}

#[test]
fn barline_avoidance_shifts_colliding_clef_in_both_directions() {
    let before = resolve_barline_avoidance(10.0, 8.0, 1.8, 0.6, true);
    assert!(before.is_ok());
    if let Ok(res) = before {
        assert!(res.had_collision);
        assert!((res.actual_gap_to_barline_sp - 0.6).abs() < 1e-9);
        assert!(res.applied_shift_sp < 0.0);
        assert!((res.clef_right_x_sp - 9.4).abs() < 1e-9);
    }

    let after = resolve_barline_avoidance(10.0, 10.2, 1.8, 0.6, false);
    assert!(after.is_ok());
    if let Ok(res) = after {
        assert!(res.had_collision);
        assert!((res.actual_gap_to_barline_sp - 0.6).abs() < 1e-9);
        assert!(res.applied_shift_sp > 0.0);
        assert!((res.clef_left_x_sp - 10.6).abs() < 1e-9);
    }

    let clear = resolve_barline_avoidance(10.0, 6.0, 1.8, 0.6, true);
    assert!(clear.is_ok());
    if let Ok(res) = clear {
        assert!(!res.had_collision);
        assert!((res.applied_shift_sp).abs() < 1e-9);
    }
}

#[test]
fn key_signature_positions_differ_by_clef_and_stay_valid() {
    let d_major = key_sig(2);
    assert_eq!(
        d_major.default_accidental_for_letter(PitchLetter::F),
        AccidentalKind::Sharp
    );
    assert_eq!(
        d_major.default_accidental_for_letter(PitchLetter::C),
        AccidentalKind::Sharp
    );
    assert_eq!(
        d_major.default_accidental_for_letter(PitchLetter::G),
        AccidentalKind::Natural
    );

    let treble_pos = d_major.glyph_positions_for_clef(ClefKind::Treble);
    let bass_pos = d_major.glyph_positions_for_clef(ClefKind::Bass);
    let alto_pos = d_major.glyph_positions_for_clef(ClefKind::Alto);
    let tenor_pos = d_major.glyph_positions_for_clef(ClefKind::Tenor);

    assert_eq!(treble_pos.len(), 2);
    assert_eq!(bass_pos.len(), 2);
    assert_eq!(alto_pos.len(), 2);
    assert_eq!(tenor_pos.len(), 2);
    assert_eq!(treble_pos[0].staff_step, 8);
    assert_eq!(bass_pos[0].staff_step, 6);
    assert_eq!(alto_pos[0].staff_step, 7);
    assert_eq!(tenor_pos[0].staff_step, 2);

    let b_flat = key_sig(-2);
    assert!(b_flat.prefers_flats());
    assert_eq!(
        b_flat.default_accidental_for_letter(PitchLetter::B),
        AccidentalKind::Flat
    );
    assert_eq!(
        b_flat.glyph_positions_for_clef(ClefKind::Treble)[0].staff_step,
        4
    );
}

#[test]
fn accidental_tracker_recalculates_courtesy_after_mid_measure_clef_change() {
    let mut tracker = MeasureAccidentalTracker::new(key_sig(1));
    let f_nat_4 = pitch(PitchLetter::F, 4, AccidentalKind::Natural);
    let f_sharp_4 = pitch(PitchLetter::F, 4, AccidentalKind::Sharp);
    let f_nat_5 = pitch(PitchLetter::F, 5, AccidentalKind::Natural);

    let r1 = tracker.process_note(f_nat_4, true);
    assert_eq!(r1.displayed_accidental, Some(AccidentalKind::Natural));
    assert_eq!(r1.reason, AccidentalReason::ExplicitChange);
    assert_eq!(tracker.override_count(), 1);

    let r2 = tracker.process_note(f_nat_4, true);
    assert_eq!(r2.displayed_accidental, None);
    assert_eq!(r2.reason, AccidentalReason::InheritedFromContext);

    tracker.mark_clef_changed();

    let r3 = tracker.process_note(f_nat_4, true);
    assert_eq!(r3.displayed_accidental, Some(AccidentalKind::Natural));
    assert!(r3.is_courtesy);
    assert_eq!(r3.reason, AccidentalReason::PostClefCourtesy);

    let r4 = tracker.process_note(f_nat_5, true);
    assert_eq!(r4.displayed_accidental, Some(AccidentalKind::Natural));
    assert_eq!(r4.reason, AccidentalReason::ExplicitChange);

    let r5 = tracker.process_note(f_sharp_4, true);
    assert_eq!(r5.displayed_accidental, Some(AccidentalKind::Sharp));
    assert_eq!(r5.reason, AccidentalReason::ExplicitChange);
}

#[test]
fn engine_auto_generates_cautionary_clef_on_system_break_only() {
    let cfg = ClefChangeScaleConfig::default();
    let seq = match build_default_measure_sequence(4, 2, 1920, 12.0, key_sig(1)) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut engine = match ClefChangeWarningEngine::new(ClefSpec::new(ClefKind::Treble), cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    for m in seq {
        assert!(engine.add_measure(m).is_ok());
    }

    assert!(
        engine
            .add_clef_change(ClefChangeEvent {
                id: 1,
                measure_number: 2,
                tick_in_measure: 960,
                target_clef: ClefSpec::new(ClefKind::Alto),
                preferred_barline_offset_sp: 0.3,
            })
            .is_ok()
    );

    assert!(
        engine
            .add_clef_change(ClefChangeEvent {
                id: 2,
                measure_number: 3,
                tick_in_measure: 0,
                target_clef: ClefSpec::new(ClefKind::Bass),
                preferred_barline_offset_sp: 0.8,
            })
            .is_ok()
    );

    assert!(
        engine
            .add_note(ScoreNoteEvent {
                id: 100,
                measure_number: 2,
                tick_in_measure: 0,
                pitch: pitch(PitchLetter::F, 4, AccidentalKind::Natural),
            })
            .is_ok()
    );
    assert!(
        engine
            .add_note(ScoreNoteEvent {
                id: 101,
                measure_number: 2,
                tick_in_measure: 1200,
                pitch: pitch(PitchLetter::F, 4, AccidentalKind::Natural),
            })
            .is_ok()
    );
    assert!(
        engine
            .add_note(ScoreNoteEvent {
                id: 102,
                measure_number: 3,
                tick_in_measure: 0,
                pitch: pitch(PitchLetter::C, 3, AccidentalKind::Natural),
            })
            .is_ok()
    );

    let report = match engine.evaluate() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(report.initial_clef.kind, ClefKind::Treble);
    assert_eq!(report.final_clef.kind, ClefKind::Bass);
    assert_eq!(report.total_mid_measure_changes(), 1);
    assert_eq!(report.total_system_start_changes(), 1);
    assert_eq!(report.total_cautionary_warnings(), 1);
    assert_eq!(report.courtesy_accidental_count, 1);

    let warn = &report.cautionary_warnings[0];
    assert_eq!(warn.host_measure_number, 2);
    assert_eq!(warn.host_system_number, 1);
    assert_eq!(warn.target_measure_number, 3);
    assert_eq!(warn.target_system_number, 2);
    assert_eq!(warn.warning_clef.kind, ClefKind::Bass);
    assert!(warn.scale_ratio >= 0.66 && warn.scale_ratio <= 0.75);

    let mid = &report.placed_clefs[0];
    assert_eq!(mid.role, ClefPlacementRole::MidMeasure);
    assert!(mid.scale_ratio >= 0.66 && mid.scale_ratio <= 0.75);

    let summary = summarize_report_zh(&report);
    assert!(summary.contains("行尾预警：1"));
    assert!(summary.contains("小节内切换：1"));
}

#[test]
fn engine_flags_redundant_clef_change_and_skips_cautionary_warning() {
    let cfg = ClefChangeScaleConfig::default();
    let mut engine = match ClefChangeWarningEngine::new(ClefSpec::new(ClefKind::Treble), cfg) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let m1 = MeasureLayoutInfo {
        measure_number: 1,
        system_number: 1,
        length_ticks: 1920,
        start_x_sp: 0.0,
        end_x_sp: 10.0,
        key_signature: key_sig(0),
        is_first_in_system: true,
        is_last_in_system: true,
    };
    let m2 = MeasureLayoutInfo {
        measure_number: 2,
        system_number: 2,
        length_ticks: 1920,
        start_x_sp: 0.0,
        end_x_sp: 10.0,
        key_signature: key_sig(0),
        is_first_in_system: true,
        is_last_in_system: true,
    };
    assert!(engine.add_measure(m1).is_ok());
    assert!(engine.add_measure(m2).is_ok());
    assert!(
        engine
            .add_clef_change(ClefChangeEvent {
                id: 7,
                measure_number: 2,
                tick_in_measure: 0,
                target_clef: ClefSpec::new(ClefKind::Treble),
                preferred_barline_offset_sp: 0.5,
            })
            .is_ok()
    );

    let report = match engine.evaluate() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.redundant_change_count, 1);
    assert_eq!(report.total_cautionary_warnings(), 0);
    assert!(
        report
            .audit_issues
            .iter()
            .any(|i| i.severity == AuditSeverity::Info && i.message.contains("冗余"))
    );
}

#[test]
fn recommend_clef_picks_minimum_ledger_line_clef() {
    let cfg = ClefChangeScaleConfig::default();
    let low_pitches = vec![
        pitch(PitchLetter::G, 2, AccidentalKind::Natural),
        pitch(PitchLetter::B, 2, AccidentalKind::Natural),
        pitch(PitchLetter::D, 3, AccidentalKind::Natural),
        pitch(PitchLetter::F, 3, AccidentalKind::Natural),
    ];
    assert_eq!(
        recommend_clef_for_pitches(&low_pitches, &cfg),
        Ok((ClefKind::Bass, 0))
    );

    let mid_pitches = vec![
        pitch(PitchLetter::F, 3, AccidentalKind::Natural),
        pitch(PitchLetter::C, 4, AccidentalKind::Natural),
        pitch(PitchLetter::G, 4, AccidentalKind::Natural),
    ];
    assert_eq!(
        recommend_clef_for_pitches(&mid_pitches, &cfg),
        Ok((ClefKind::Alto, 0))
    );

    assert_eq!(
        recommend_clef_for_pitches(&[], &cfg),
        Err(ClefChangeError::EmptyNoteList)
    );
}

#[test]
fn compare_all_clefs_and_cautionary_budget_with_key_restatement() {
    let mut cfg = ClefChangeScaleConfig::default();
    cfg.restate_key_signature_on_cautionary = true;
    let c4 = pitch(PitchLetter::C, 4, AccidentalKind::Natural);
    let map = compare_all_clefs_for_pitch(c4, &cfg);
    assert_eq!(map.len(), 4);
    assert_eq!(map.get(&ClefKind::Alto).map(|c| c.staff_step), Some(4));
    assert_eq!(map.get(&ClefKind::Tenor).map(|c| c.staff_step), Some(6));

    let budget_no_key = {
        let mut c = cfg.clone();
        c.restate_key_signature_on_cautionary = false;
        compute_cautionary_clearance_budget(ClefKind::Bass, key_sig(3), &c)
    };
    let budget_with_key = compute_cautionary_clearance_budget(ClefKind::Bass, key_sig(3), &cfg);
    assert!(budget_no_key.is_ok());
    assert!(budget_with_key.is_ok());
    if let (Ok(a), Ok(b)) = (budget_no_key, budget_with_key) {
        assert!(b > a);
    }
}
