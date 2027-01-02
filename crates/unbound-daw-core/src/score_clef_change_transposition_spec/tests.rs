use super::{
    ClefChangeEvent, ClefChangePlacement, ClefKind, ClefSpecError, DiatonicNote, DiatonicPitch,
    MeasureTick, StaffPosition, effective_clef_at, pitch_to_staff_position,
    recommend_clef_for_range, remap_staff_position_for_clef_change,
    sounding_pitch_to_written_pitch, staff_position_to_pitch, validate_clef_timeline,
    written_pitch_to_sounding_pitch,
};
use std::collections::{BTreeMap, BTreeSet};

fn pitch(note: DiatonicNote, octave: i8, alteration: i8) -> DiatonicPitch {
    match DiatonicPitch::new(note, octave, alteration) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "构造测试音高失败: {}", err);
            DiatonicPitch {
                note: DiatonicNote::C,
                octave: 4,
                alteration: 0,
            }
        }
    }
}

#[test]
fn standard_clefs_anchor_lines_and_reference_pitches() {
    let g4 = pitch(DiatonicNote::G, 4, 0);
    let f3 = pitch(DiatonicNote::F, 3, 0);
    let c4 = pitch(DiatonicNote::C, 4, 0);

    assert_eq!(
        pitch_to_staff_position(ClefKind::Treble, g4).line_number(),
        Some(2)
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Bass, f3).line_number(),
        Some(4)
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Alto, c4).line_number(),
        Some(3)
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Tenor, c4).line_number(),
        Some(4)
    );

    assert_eq!(
        pitch_to_staff_position(ClefKind::Treble, c4),
        StaffPosition {
            step_from_bottom_line: -2
        }
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Treble, c4).ledger_line_count(),
        1
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Bass, c4),
        StaffPosition {
            step_from_bottom_line: 10
        }
    );
    assert_eq!(
        pitch_to_staff_position(ClefKind::Bass, c4).ledger_line_count(),
        1
    );
}

#[test]
fn octave_transposing_clefs_round_trip_and_shift() {
    let g4 = pitch(DiatonicNote::G, 4, 0);
    let g5 = pitch(DiatonicNote::G, 5, 0);
    let g3 = pitch(DiatonicNote::G, 3, 0);
    let f3 = pitch(DiatonicNote::F, 3, 0);
    let f4 = pitch(DiatonicNote::F, 4, 0);
    let f2 = pitch(DiatonicNote::F, 2, 0);

    assert_eq!(
        written_pitch_to_sounding_pitch(ClefKind::TrebleOctaveUp, g4),
        Ok(g5)
    );
    assert_eq!(
        written_pitch_to_sounding_pitch(ClefKind::TrebleOctaveDown, g4),
        Ok(g3)
    );
    assert_eq!(
        written_pitch_to_sounding_pitch(ClefKind::BassOctaveUp, f3),
        Ok(f4)
    );
    assert_eq!(
        written_pitch_to_sounding_pitch(ClefKind::BassOctaveDown, f3),
        Ok(f2)
    );

    assert_eq!(
        sounding_pitch_to_written_pitch(ClefKind::TrebleOctaveDown, g3),
        Ok(g4)
    );
    assert_eq!(
        sounding_pitch_to_written_pitch(ClefKind::BassOctaveUp, f4),
        Ok(f3)
    );

    for clef in ClefKind::all() {
        for step in 0..=8 {
            let pos = StaffPosition {
                step_from_bottom_line: step,
            };
            let mapped = staff_position_to_pitch(clef, pos, 1);
            assert!(mapped.is_ok());
            if let Ok(resolved) = mapped {
                assert_eq!(pitch_to_staff_position(clef, resolved), pos);
                assert_eq!(resolved.alteration, 1);
            }
        }
    }
}

#[test]
fn remap_middle_c_from_treble_to_alto_and_bass() {
    let c4 = pitch(DiatonicNote::C, 4, 0);
    let treble_to_alto = remap_staff_position_for_clef_change(ClefKind::Treble, ClefKind::Alto, c4);
    assert_eq!(treble_to_alto.old_position.step_from_bottom_line, -2);
    assert_eq!(treble_to_alto.new_position.step_from_bottom_line, 4);
    assert_eq!(treble_to_alto.step_delta, 6);
    assert_eq!(treble_to_alto.ledger_delta, -1);

    let treble_to_bass = remap_staff_position_for_clef_change(ClefKind::Treble, ClefKind::Bass, c4);
    assert_eq!(treble_to_bass.new_position.step_from_bottom_line, 10);
    assert_eq!(treble_to_bass.ledger_delta, 0);
}

#[test]
fn midi_conversion_and_validation_errors() {
    let c4 = pitch(DiatonicNote::C, 4, 0);
    let fs4 = pitch(DiatonicNote::F, 4, 1);
    let bb3 = pitch(DiatonicNote::B, 3, -1);
    assert_eq!(c4.midi_note(), Ok(60));
    assert_eq!(fs4.midi_note(), Ok(66));
    assert_eq!(bb3.midi_note(), Ok(58));

    assert_eq!(
        DiatonicPitch::new(DiatonicNote::C, 11, 0),
        Err(ClefSpecError::InvalidOctave { octave: 11 })
    );
    assert_eq!(
        DiatonicPitch::new(DiatonicNote::C, 4, 3),
        Err(ClefSpecError::InvalidAlteration { alteration: 3 })
    );
    let c_neg1_bb = pitch(DiatonicNote::C, -1, -2);
    assert_eq!(
        c_neg1_bb.midi_note(),
        Err(ClefSpecError::MidiOutOfRange { value: -2 })
    );
}

#[test]
fn recommend_clef_chooses_lowest_ledger_overhead() {
    let c2 = pitch(DiatonicNote::C, 2, 0);
    let c4 = pitch(DiatonicNote::C, 4, 0);
    let bass_rec = recommend_clef_for_range(c2, c4);
    assert!(bass_rec.is_ok());
    if let Ok(rec) = bass_rec {
        assert_eq!(rec.clef, ClefKind::Bass);
    }

    let c3 = pitch(DiatonicNote::C, 3, 0);
    let c5 = pitch(DiatonicNote::C, 5, 0);
    let alto_rec = recommend_clef_for_range(c3, c5);
    assert!(alto_rec.is_ok());
    if let Ok(rec) = alto_rec {
        assert_eq!(rec.clef, ClefKind::Alto);
    }

    assert!(recommend_clef_for_range(c5, c3).is_err());
}

#[test]
fn timeline_accepts_valid_mid_measure_and_courtesy_clefs() {
    let mut initial = BTreeMap::new();
    initial.insert(1, ClefKind::Treble);
    let mut system_ends = BTreeSet::new();
    system_ends.insert(2);

    let events = vec![
        ClefChangeEvent {
            staff_id: 1,
            position: MeasureTick {
                measure: 1,
                tick_in_measure: 480,
            },
            measure_length_ticks: 960,
            clef: ClefKind::Alto,
            placement: ClefChangePlacement::MidMeasure,
            scale_percent: 75,
            is_courtesy: false,
            target_measure: None,
        },
        ClefChangeEvent {
            staff_id: 1,
            position: MeasureTick {
                measure: 2,
                tick_in_measure: 960,
            },
            measure_length_ticks: 960,
            clef: ClefKind::Bass,
            placement: ClefChangePlacement::CourtesyEndOfMeasure,
            scale_percent: 70,
            is_courtesy: true,
            target_measure: Some(3),
        },
        ClefChangeEvent {
            staff_id: 1,
            position: MeasureTick {
                measure: 3,
                tick_in_measure: 0,
            },
            measure_length_ticks: 960,
            clef: ClefKind::Bass,
            placement: ClefChangePlacement::MeasureStart,
            scale_percent: 100,
            is_courtesy: false,
            target_measure: None,
        },
    ];

    let report = validate_clef_timeline(&initial, &events, &system_ends);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.staff_count, 1);
        assert_eq!(rep.effective_change_count, 2);
        assert_eq!(rep.courtesy_clef_count, 1);
        assert_eq!(rep.final_clefs.get(&1), Some(&ClefKind::Bass));
        assert!(rep.verified_courtesy_measures.contains(&(1, 2)));
    }

    assert_eq!(
        effective_clef_at(
            &initial,
            &events,
            1,
            MeasureTick {
                measure: 1,
                tick_in_measure: 0
            }
        ),
        Ok(ClefKind::Treble)
    );
    assert_eq!(
        effective_clef_at(
            &initial,
            &events,
            1,
            MeasureTick {
                measure: 1,
                tick_in_measure: 480
            }
        ),
        Ok(ClefKind::Alto)
    );
    assert_eq!(
        effective_clef_at(
            &initial,
            &events,
            1,
            MeasureTick {
                measure: 2,
                tick_in_measure: 960
            }
        ),
        Ok(ClefKind::Alto)
    );
    assert_eq!(
        effective_clef_at(
            &initial,
            &events,
            1,
            MeasureTick {
                measure: 3,
                tick_in_measure: 0
            }
        ),
        Ok(ClefKind::Bass)
    );
}

#[test]
fn timeline_rejects_mismatched_and_missing_courtesy_clefs() {
    let mut initial = BTreeMap::new();
    initial.insert(1, ClefKind::Treble);
    let mut system_ends = BTreeSet::new();
    system_ends.insert(1);

    let missing_courtesy = vec![ClefChangeEvent {
        staff_id: 1,
        position: MeasureTick {
            measure: 2,
            tick_in_measure: 0,
        },
        measure_length_ticks: 960,
        clef: ClefKind::Bass,
        placement: ClefChangePlacement::MeasureStart,
        scale_percent: 100,
        is_courtesy: false,
        target_measure: None,
    }];
    assert_eq!(
        validate_clef_timeline(&initial, &missing_courtesy, &system_ends),
        Err(ClefSpecError::MissingCourtesyClefAtSystemBreak {
            staff_id: 1,
            system_end_measure: 1,
            next_measure: 2,
            expected_clef: ClefKind::Bass,
        })
    );

    let mismatched = vec![
        ClefChangeEvent {
            staff_id: 1,
            position: MeasureTick {
                measure: 1,
                tick_in_measure: 960,
            },
            measure_length_ticks: 960,
            clef: ClefKind::Tenor,
            placement: ClefChangePlacement::CourtesyEndOfMeasure,
            scale_percent: 75,
            is_courtesy: true,
            target_measure: Some(2),
        },
        ClefChangeEvent {
            staff_id: 1,
            position: MeasureTick {
                measure: 2,
                tick_in_measure: 0,
            },
            measure_length_ticks: 960,
            clef: ClefKind::Bass,
            placement: ClefChangePlacement::MeasureStart,
            scale_percent: 100,
            is_courtesy: false,
            target_measure: None,
        },
    ];
    assert_eq!(
        validate_clef_timeline(&initial, &mismatched, &system_ends),
        Err(ClefSpecError::CourtesyClefTargetMismatch {
            staff_id: 1,
            courtesy_measure: 1,
            courtesy_clef: ClefKind::Tenor,
            next_measure_clef: Some(ClefKind::Bass),
        })
    );
}

#[test]
fn timeline_rejects_redundant_duplicate_and_invalid_shape_events() {
    let mut initial = BTreeMap::new();
    initial.insert(1, ClefKind::Treble);
    let empty_ends = BTreeSet::new();

    let redundant = vec![ClefChangeEvent {
        staff_id: 1,
        position: MeasureTick {
            measure: 2,
            tick_in_measure: 0,
        },
        measure_length_ticks: 960,
        clef: ClefKind::Treble,
        placement: ClefChangePlacement::MeasureStart,
        scale_percent: 100,
        is_courtesy: false,
        target_measure: None,
    }];
    assert_eq!(
        validate_clef_timeline(&initial, &redundant, &empty_ends),
        Err(ClefSpecError::RedundantClefChange {
            staff_id: 1,
            measure: 2,
            tick: 0,
            clef: ClefKind::Treble,
        })
    );

    let bad_scale = vec![ClefChangeEvent {
        staff_id: 1,
        position: MeasureTick {
            measure: 2,
            tick_in_measure: 0,
        },
        measure_length_ticks: 960,
        clef: ClefKind::Bass,
        placement: ClefChangePlacement::MeasureStart,
        scale_percent: 40,
        is_courtesy: false,
        target_measure: None,
    }];
    assert_eq!(
        validate_clef_timeline(&initial, &bad_scale, &empty_ends),
        Err(ClefSpecError::InvalidScalePercent {
            staff_id: 1,
            measure: 2,
            scale_percent: 40,
        })
    );
}
