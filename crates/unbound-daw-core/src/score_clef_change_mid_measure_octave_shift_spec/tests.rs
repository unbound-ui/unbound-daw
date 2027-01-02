use super::*;

#[test]
fn middle_c_staff_positions_match_standard_clefs() {
    let middle_c = DiatonicPitch::new(DiatonicLetter::C, 4, 0);
    assert_eq!(
        compute_pitch_staff_placement(middle_c, ClefSpec::treble()).staff_pos,
        -2
    );
    assert_eq!(
        compute_pitch_staff_placement(middle_c, ClefSpec::bass()).staff_pos,
        10
    );
    assert_eq!(
        compute_pitch_staff_placement(middle_c, ClefSpec::alto()).staff_pos,
        4
    );
    assert_eq!(
        compute_pitch_staff_placement(middle_c, ClefSpec::tenor()).staff_pos,
        6
    );
}

#[test]
fn octave_shifted_clefs_recalculate_written_pitch_and_ledgers() {
    let high_g = DiatonicPitch::new(DiatonicLetter::G, 5, 0);
    let treble_plain = compute_pitch_staff_placement(high_g, ClefSpec::treble());
    let treble_8va = compute_pitch_staff_placement(high_g, ClefSpec::treble_8va());
    assert_eq!(treble_plain.staff_pos, 9);
    assert_eq!(treble_8va.staff_pos, 2);
    assert_eq!(treble_8va.written_pitch.octave, 4);
    assert!(treble_8va.default_stem_up);
    assert!(!treble_plain.default_stem_up);

    let choral_tenor_c3 = DiatonicPitch::new(DiatonicLetter::C, 3, 0);
    let treble_8vb = compute_pitch_staff_placement(choral_tenor_c3, ClefSpec::treble_8vb());
    assert_eq!(treble_8vb.staff_pos, -2);
    assert_eq!(treble_8vb.ledger_positions, vec![-2]);
    assert_eq!(treble_8vb.written_pitch.octave, 4);
}

#[test]
fn mid_measure_clef_change_reduces_size_and_eliminates_overlap() -> Result<(), MidMeasureClefError>
{
    let mut spec = MeasureClefSpec::new(0, 3840, ClefSpec::treble());
    spec.clef_changes.push(MidMeasureClefEvent::new(
        1920,
        ClefSpec::bass(),
        ClefChangePlacement::MidMeasure,
    ));
    spec.notes.push(NoteEventInput::new(
        1,
        0,
        DiatonicPitch::new(DiatonicLetter::G, 4, 0),
        1.0,
    ));
    spec.notes.push(
        NoteEventInput::new(2, 1920, DiatonicPitch::new(DiatonicLetter::F, 3, 1), 4.0)
            .with_accidental(1.05),
    );
    spec.notes.push(NoteEventInput::new(
        3,
        2880,
        DiatonicPitch::new(DiatonicLetter::C, 3, 0),
        7.0,
    ));

    let plan = resolve_mid_measure_clefs(&spec)?;
    assert_eq!(plan.engraved_clefs.len(), 1);
    let glyph = plan.engraved_clefs[0];
    assert!((glyph.scale - 0.75).abs() < 1.0e-9);
    assert!(glyph.advance_sp > glyph.glyph_width_sp);
    assert_eq!(plan.resolved_notes.len(), 3);
    assert_eq!(plan.resolved_notes[0].active_clef, ClefSpec::treble());
    assert_eq!(plan.resolved_notes[0].placement.staff_pos, 2);
    assert_eq!(plan.resolved_notes[1].active_clef, ClefSpec::bass());
    assert_eq!(plan.resolved_notes[1].placement.staff_pos, 6);
    assert_eq!(plan.resolved_notes[2].placement.staff_pos, 3);
    assert!(plan.max_ledger_lines_with_changes <= plan.max_ledger_lines_without_changes);
    plan.check_no_overlap()?;
    Ok(())
}

#[test]
fn multiple_mid_measure_clef_changes_and_courtesy_clef() -> Result<(), MidMeasureClefError> {
    let mut spec = MeasureClefSpec::new(4, 3840, ClefSpec::bass());
    spec.clef_changes.push(MidMeasureClefEvent::new(
        960,
        ClefSpec::alto(),
        ClefChangePlacement::MidMeasure,
    ));
    spec.clef_changes.push(MidMeasureClefEvent::new(
        2400,
        ClefSpec::treble_8va(),
        ClefChangePlacement::MidMeasure,
    ));
    spec.clef_changes.push(MidMeasureClefEvent::new(
        3840,
        ClefSpec::bass(),
        ClefChangePlacement::CourtesyEndOfMeasure,
    ));
    spec.notes.push(NoteEventInput::new(
        10,
        0,
        DiatonicPitch::new(DiatonicLetter::G, 2, 0),
        0.5,
    ));
    spec.notes.push(NoteEventInput::new(
        11,
        960,
        DiatonicPitch::new(DiatonicLetter::C, 4, 0),
        3.0,
    ));
    spec.notes.push(NoteEventInput::new(
        12,
        2400,
        DiatonicPitch::new(DiatonicLetter::C, 6, 0),
        6.0,
    ));

    let plan = resolve_mid_measure_clefs(&spec)?;
    assert_eq!(plan.courtesy_clefs_emitted, 1);
    assert_eq!(plan.engraved_clefs.len(), 3);
    assert!(plan.engraved_clefs[1].has_octave_tag);
    assert!(plan.engraved_clefs[1].y_max_sp > plan.engraved_clefs[0].y_max_sp);
    assert_eq!(plan.active_clef_at(500), Some(ClefSpec::bass()));
    assert_eq!(plan.active_clef_at(960), Some(ClefSpec::alto()));
    assert_eq!(plan.active_clef_at(2500), Some(ClefSpec::treble_8va()));
    assert_eq!(plan.active_clef_at(3840), Some(ClefSpec::bass()));
    assert_eq!(plan.clef_change_counts.get(&ClefKind::Alto), Some(&1));
    assert_eq!(plan.clef_change_counts.get(&ClefKind::Treble), Some(&1));
    plan.check_no_overlap()?;
    Ok(())
}

#[test]
fn clef_switch_delta_reports_stem_flip_and_ledgers() {
    let middle_c = DiatonicPitch::new(DiatonicLetter::C, 4, 0);
    let delta = recalculate_pitch_on_clef_switch(middle_c, ClefSpec::treble(), ClefSpec::bass());
    assert_eq!(delta.old_staff_pos, -2);
    assert_eq!(delta.new_staff_pos, 10);
    assert_eq!(delta.staff_pos_delta, 12);
    assert_eq!(delta.old_ledger_count, 1);
    assert_eq!(delta.new_ledger_count, 1);
    assert!(delta.stem_flipped);
}

#[test]
fn ledger_lines_count_correctly_above_and_below() {
    assert_eq!(compute_ledger_positions(-1), Vec::<i32>::new());
    assert_eq!(compute_ledger_positions(-2), vec![-2]);
    assert_eq!(compute_ledger_positions(-5), vec![-2, -4]);
    assert_eq!(compute_ledger_positions(9), Vec::<i32>::new());
    assert_eq!(compute_ledger_positions(10), vec![10]);
    assert_eq!(compute_ledger_positions(14), vec![10, 12, 14]);
}

#[test]
fn suggest_optimal_clef_picks_expected_clefs() {
    let low_passage = [
        DiatonicPitch::new(DiatonicLetter::C, 3, 0),
        DiatonicPitch::new(DiatonicLetter::E, 3, 0),
        DiatonicPitch::new(DiatonicLetter::G, 3, 0),
    ];
    assert_eq!(
        suggest_optimal_clef_for_pitches(&low_passage),
        ClefSpec::bass()
    );

    let high_8va_passage = [
        DiatonicPitch::new(DiatonicLetter::C, 6, 0),
        DiatonicPitch::new(DiatonicLetter::D, 6, 0),
        DiatonicPitch::new(DiatonicLetter::E, 6, 0),
    ];
    assert_eq!(
        suggest_optimal_clef_for_pitches(&high_8va_passage),
        ClefSpec::treble_8va()
    );

    let very_high_15ma = [
        DiatonicPitch::new(DiatonicLetter::G, 6, 0),
        DiatonicPitch::new(DiatonicLetter::A, 6, 0),
        DiatonicPitch::new(DiatonicLetter::B, 6, 0),
    ];
    assert_eq!(
        suggest_optimal_clef_for_pitches(&very_high_15ma),
        ClefSpec::new(ClefKind::Treble, OctaveShiftKind::QuindicesimaAlta)
    );
}

#[test]
fn validation_rejects_bad_inputs_with_chinese_errors() {
    let mut bad_zero = MeasureClefSpec::new(0, 0, ClefSpec::treble());
    bad_zero.ticks_per_measure = 0;
    let err_zero = resolve_mid_measure_clefs(&bad_zero).err();
    assert!(err_zero.is_some());
    if let Some(err) = err_zero {
        assert!(err.to_string().contains("不能为零"));
    }

    let mut bad_redundant = MeasureClefSpec::new(0, 3840, ClefSpec::treble());
    bad_redundant.clef_changes.push(MidMeasureClefEvent::new(
        1920,
        ClefSpec::treble(),
        ClefChangePlacement::MidMeasure,
    ));
    let err_red = resolve_mid_measure_clefs(&bad_redundant).err();
    assert!(err_red.is_some());
    if let Some(err) = err_red {
        assert!(err.to_string().contains("相同"));
    }

    let mut bad_placement = MeasureClefSpec::new(0, 3840, ClefSpec::treble());
    bad_placement.clef_changes.push(MidMeasureClefEvent::new(
        0,
        ClefSpec::bass(),
        ClefChangePlacement::MidMeasure,
    ));
    let err_pl = resolve_mid_measure_clefs(&bad_placement).err();
    assert!(err_pl.is_some());
    if let Some(err) = err_pl {
        assert!(err.to_string().contains("不匹配"));
    }

    let mut bad_scale = MeasureClefSpec::new(0, 3840, ClefSpec::treble());
    bad_scale.metrics.mid_measure_scale = 0.2;
    let err_sc = resolve_mid_measure_clefs(&bad_scale).err();
    assert!(err_sc.is_some());
    if let Some(err) = err_sc {
        assert!(err.to_string().contains("缩放比例"));
    }
}
