use super::*;

fn pitch(octave: i8, letter: DiatonicLetter) -> DiatonicPitch {
    DiatonicPitch::new(octave, letter)
}

fn note(
    note_id: u64,
    staff_index: u16,
    measure_index: u32,
    tick_in_measure: u32,
    p: DiatonicPitch,
) -> NotePositionInput {
    NotePositionInput {
        note_id,
        staff_index,
        measure_index,
        tick_in_measure,
        pitch: p,
    }
}

#[test]
fn middle_c_coordinates_across_all_standard_and_octave_clefs() {
    let c4 = pitch(4, DiatonicLetter::C);

    let treble = StaffCoordinate::compute(ClefKind::Treble, c4, 1.75);
    assert_eq!(treble.staff_step, -2);
    assert_eq!(treble.ledger_lines_below, 1);
    assert_eq!(treble.ledger_lines_above, 0);
    assert!(!treble.in_staff);
    assert_eq!(treble.stem_direction, StemDirection::Up);

    let treble_8va = StaffCoordinate::compute(ClefKind::Treble8vaUp, c4, 1.75);
    assert_eq!(treble_8va.staff_step, -9);
    assert_eq!(treble_8va.ledger_lines_below, 4);

    let treble_8vb = StaffCoordinate::compute(ClefKind::Treble8vbDown, c4, 1.75);
    assert_eq!(treble_8vb.staff_step, 5);
    assert!(treble_8vb.in_staff);
    assert_eq!(treble_8vb.stem_direction, StemDirection::Down);

    let bass = StaffCoordinate::compute(ClefKind::Bass, c4, 1.75);
    assert_eq!(bass.staff_step, 10);
    assert_eq!(bass.ledger_lines_above, 1);
    assert_eq!(bass.stem_direction, StemDirection::Down);

    let bass_8va = StaffCoordinate::compute(ClefKind::Bass8vaUp, c4, 1.75);
    assert_eq!(bass_8va.staff_step, 3);
    assert!(bass_8va.in_staff);

    let bass_8vb = StaffCoordinate::compute(ClefKind::Bass8vbDown, c4, 1.75);
    assert_eq!(bass_8vb.staff_step, 17);
    assert_eq!(bass_8vb.ledger_lines_above, 4);

    let alto = StaffCoordinate::compute(ClefKind::Alto, c4, 1.75);
    assert_eq!(alto.staff_step, 4);
    assert_eq!(alto.total_ledger_lines, 0);
    assert_eq!(alto.y_from_top_sp, 2.0);
    assert_eq!(alto.y_from_bottom_sp, 2.0);
    assert_eq!(alto.stem_direction, StemDirection::Down);

    let tenor = StaffCoordinate::compute(ClefKind::Tenor, c4, 1.75);
    assert_eq!(tenor.staff_step, 6);
    assert_eq!(tenor.total_ledger_lines, 0);
    assert_eq!(tenor.y_from_top_sp, 1.0);
}

#[test]
fn mid_measure_clef_change_recalculates_note_positions_and_reduces_ledgers() {
    let changes = vec![MidMeasureClefChange {
        change_id: 101,
        staff_index: 0,
        measure_index: 2,
        tick_in_measure: 1920,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Bass,
        is_courtesy: false,
        scale_override: None,
    }];
    let plan = match ClefTimelinePlan::build(
        0,
        ClefKind::Treble,
        &changes,
        ClefPreviewPolicy::default(),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let notes = vec![
        note(1, 0, 2, 0, pitch(4, DiatonicLetter::G)),
        note(2, 0, 2, 1920, pitch(3, DiatonicLetter::F)),
        note(3, 0, 2, 2880, pitch(2, DiatonicLetter::G)),
    ];
    let report = match plan.recalculate_notes(&notes, &BTreeSet::new()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    assert_eq!(report.summary.total_notes, 3);
    assert_eq!(report.summary.repositioned_notes, 2);
    assert_eq!(report.summary.mid_measure_change_count, 1);
    assert_eq!(report.summary.courtesy_preview_count, 0);
    assert!(!report.positions[0].clef_changed);
    assert!(report.positions[1].clef_changed);
    assert_eq!(report.positions[1].active_coord.staff_step, 6);
    assert_eq!(report.positions[2].active_coord.staff_step, 0);
    assert!(report.summary.max_ledger_after < report.summary.max_ledger_before);
}

#[test]
fn system_break_emits_scaled_parenthesized_courtesy_preview() {
    let changes = vec![MidMeasureClefChange {
        change_id: 201,
        staff_index: 1,
        measure_index: 4,
        tick_in_measure: 0,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Tenor,
        is_courtesy: false,
        scale_override: None,
    }];
    let policy = ClefPreviewPolicy::default();
    let plan = match ClefTimelinePlan::build(1, ClefKind::Bass, &changes, policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut system_ends = BTreeSet::new();
    system_ends.insert(3);
    let notes = vec![
        note(10, 1, 3, 0, pitch(3, DiatonicLetter::D)),
        note(11, 1, 4, 0, pitch(4, DiatonicLetter::C)),
    ];
    let report = match plan.recalculate_notes(&notes, &system_ends) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.summary.courtesy_preview_count, 1);
    let marker = &report.courtesy_previews[0];
    assert_eq!(marker.measure_index, 3);
    assert_eq!(marker.upcoming_clef, ClefKind::Tenor);
    assert!(marker.glyph.parenthesized);
    assert!((marker.glyph.scale_ratio - policy.courtesy_scale).abs() < 1e-9);
    assert!(marker.glyph.total_advance_sp > marker.glyph.width_sp);
}

#[test]
fn courtesy_flag_does_not_affect_active_clef_before_next_change() {
    let changes = vec![MidMeasureClefChange {
        change_id: 301,
        staff_index: 0,
        measure_index: 1,
        tick_in_measure: 3840,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Alto,
        is_courtesy: true,
        scale_override: Some(0.65),
    }];
    let plan = match ClefTimelinePlan::build(
        0,
        ClefKind::Treble,
        &changes,
        ClefPreviewPolicy::default(),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(plan.active_clef_at(1, 3840), ClefKind::Treble);
    assert_eq!(plan.active_clef_at(2, 0), ClefKind::Treble);
}

#[test]
fn glyph_metrics_for_octave_clefs_report_numeral_positions() {
    let policy = ClefPreviewPolicy::default();
    let up = match ClefGlyphMetrics::for_placement(
        ClefKind::Treble8vaUp,
        ClefPlacementKind::MidMeasure,
        None,
        &policy,
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let down = match ClefGlyphMetrics::for_placement(
        ClefKind::Bass8vbDown,
        ClefPlacementKind::BeforeBarlineCourtesy,
        None,
        &policy,
    ) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(up.octave_numeral_position, OctaveNumeralPosition::Above);
    assert!(!up.parenthesized);
    assert_eq!(down.octave_numeral_position, OctaveNumeralPosition::Below);
    assert!(down.parenthesized);
    assert!(up.scale_ratio < 1.0);
    assert!(down.scale_ratio < up.scale_ratio);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let policy = ClefPreviewPolicy::default();
    let zero_tpm = MidMeasureClefChange {
        change_id: 1,
        staff_index: 0,
        measure_index: 0,
        tick_in_measure: 0,
        ticks_per_measure: 0,
        target_clef: ClefKind::Bass,
        is_courtesy: false,
        scale_override: None,
    };
    let err = ClefTimelinePlan::build(0, ClefKind::Treble, &[zero_tpm], policy);
    assert_eq!(err.err(), Some(ClefChangeSpecError::ZeroTicksPerMeasure));

    let dup_a = MidMeasureClefChange {
        change_id: 7,
        staff_index: 0,
        measure_index: 0,
        tick_in_measure: 480,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Alto,
        is_courtesy: false,
        scale_override: None,
    };
    let dup_b = MidMeasureClefChange {
        change_id: 7,
        staff_index: 0,
        measure_index: 0,
        tick_in_measure: 960,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Bass,
        is_courtesy: false,
        scale_override: None,
    };
    let err = ClefTimelinePlan::build(0, ClefKind::Treble, &[dup_a, dup_b], policy);
    assert_eq!(
        err.err(),
        Some(ClefChangeSpecError::DuplicateChangeId { change_id: 7 })
    );

    let conflict_b = MidMeasureClefChange {
        change_id: 8,
        staff_index: 0,
        measure_index: 0,
        tick_in_measure: 480,
        ticks_per_measure: 3840,
        target_clef: ClefKind::Tenor,
        is_courtesy: false,
        scale_override: None,
    };
    let err = ClefTimelinePlan::build(0, ClefKind::Treble, &[dup_a, conflict_b], policy);
    assert_eq!(
        err.err(),
        Some(ClefChangeSpecError::ConflictingClefAtSameTick {
            measure_index: 0,
            tick_in_measure: 480
        })
    );

    let bad_scale = ClefPreviewPolicy {
        mid_measure_scale: 0.25,
        ..policy
    };
    assert_eq!(
        ClefTimelinePlan::build(0, ClefKind::Treble, &[], bad_scale).err(),
        Some(ClefChangeSpecError::InvalidScaleRatio)
    );
}

#[test]
fn recommend_best_clef_selects_optimal_clef_for_range() {
    let cello_range = [
        pitch(3, DiatonicLetter::C),
        pitch(3, DiatonicLetter::G),
        pitch(4, DiatonicLetter::C),
        pitch(4, DiatonicLetter::D),
    ];
    let best = recommend_best_clef(&cello_range);
    assert_eq!(best, Some(ClefKind::Tenor));

    let viola_range = [
        pitch(3, DiatonicLetter::A),
        pitch(4, DiatonicLetter::C),
        pitch(4, DiatonicLetter::E),
    ];
    assert_eq!(recommend_best_clef(&viola_range), Some(ClefKind::Alto));
    assert_eq!(recommend_best_clef(&[]), None);
}
