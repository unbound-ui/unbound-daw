use super::{
    BeatFraction, ImportPolicy, MeasureBlock, MusicXmlImportError, NoteEventKind, PartScore, Pitch,
    PitchClass, RawMeasureItem, SlurMark, SlurType, TieType, TimeModification,
    import_partwise_score, lcm_u128,
};

fn note_item(
    measure: u32,
    voice: u32,
    staff: u16,
    step: PitchClass,
    octave: i8,
    duration_divisions: i64,
    ties: Vec<TieType>,
    slurs: Vec<SlurMark>,
    chord: bool,
) -> RawMeasureItem {
    RawMeasureItem {
        measure,
        voice,
        duration_divisions,
        time_modification: None,
        kind: NoteEventKind::Note {
            pitch: Pitch {
                step,
                alter: 0,
                octave,
            },
            ties,
            slurs,
            chord,
            grace: false,
            staff,
        },
    }
}

#[test]
fn beat_fraction_reduction_and_triplet_ticks() {
    let base = BeatFraction::from_divisions(2, 6).ok();
    assert_eq!(base.map(|f| (f.numerator(), f.denominator())), Some((1, 3)));

    let triplet = base.and_then(|f| {
        f.apply_time_modification(TimeModification {
            actual_notes: 3,
            normal_notes: 2,
        })
        .ok()
    });
    assert_eq!(
        triplet.map(|f| (f.numerator(), f.denominator())),
        Some((2, 9))
    );

    let tick_res = base.and_then(|f| f.to_ticks_rounded(960).ok());
    assert_eq!(tick_res, Some((320, 0)));

    let lcm = lcm_u128(480, 384).ok();
    assert_eq!(lcm, Some(1920));
}

#[test]
fn cross_measure_tie_and_continue_chain_merge_into_single_note() {
    let part = PartScore {
        part_id: String::from("P1"),
        measures: vec![
            MeasureBlock {
                number: 1,
                divisions: Some(4),
                items: vec![note_item(
                    1,
                    1,
                    1,
                    PitchClass::C,
                    4,
                    4,
                    vec![TieType::Start],
                    vec![],
                    false,
                )],
            },
            MeasureBlock {
                number: 2,
                divisions: None,
                items: vec![note_item(
                    2,
                    1,
                    1,
                    PitchClass::C,
                    4,
                    4,
                    vec![TieType::Continue],
                    vec![],
                    false,
                )],
            },
            MeasureBlock {
                number: 3,
                divisions: Some(8),
                items: vec![note_item(
                    3,
                    1,
                    1,
                    PitchClass::C,
                    4,
                    4,
                    vec![TieType::Stop],
                    vec![],
                    false,
                )],
            },
        ],
    };

    let policy = ImportPolicy::default();
    let result = import_partwise_score(&[part], &policy).ok();
    assert!(result.is_some());
    if let Some(res) = result {
        assert_eq!(res.notes.len(), 1);
        assert_eq!(res.global_lcm_divisions, 8);
        let n = &res.notes[0];
        assert_eq!(n.merged_tie_count, 2);
        assert_eq!(n.start_tick, 0);
        assert_eq!(n.end_tick, 2400);
        assert_eq!(n.midi_note, Some(60));
    }
}

#[test]
fn slur_pairing_and_cross_staff_voice_crossing_recorded() {
    let part = PartScore {
        part_id: String::from("Piano"),
        measures: vec![MeasureBlock {
            number: 1,
            divisions: Some(4),
            items: vec![
                note_item(
                    1,
                    1,
                    1,
                    PitchClass::E,
                    4,
                    2,
                    vec![],
                    vec![SlurMark {
                        slur_type: SlurType::Start,
                        number: 1,
                    }],
                    false,
                ),
                note_item(
                    1,
                    1,
                    2,
                    PitchClass::G,
                    3,
                    2,
                    vec![],
                    vec![
                        SlurMark {
                            slur_type: SlurType::Stop,
                            number: 1,
                        },
                        SlurMark {
                            slur_type: SlurType::Start,
                            number: 1,
                        },
                    ],
                    false,
                ),
                note_item(
                    1,
                    1,
                    1,
                    PitchClass::C,
                    4,
                    2,
                    vec![],
                    vec![SlurMark {
                        slur_type: SlurType::Stop,
                        number: 1,
                    }],
                    false,
                ),
            ],
        }],
    };

    let policy = ImportPolicy::default();
    let result = import_partwise_score(&[part], &policy).ok();
    assert!(result.is_some());
    if let Some(res) = result {
        assert_eq!(res.notes.len(), 3);
        assert_eq!(res.slurs.len(), 2);
        assert!(res.slurs[0].cross_staff);
        assert!(res.slurs[1].cross_staff);
        assert_eq!(res.voice_crossings.len(), 2);
        assert_eq!(res.voice_crossings[0].from_staff, 1);
        assert_eq!(res.voice_crossings[0].to_staff, 2);
    }
}

#[test]
fn backup_and_chord_share_onset_and_reject_negative_cursor() {
    let part = PartScore {
        part_id: String::from("P1"),
        measures: vec![MeasureBlock {
            number: 1,
            divisions: Some(4),
            items: vec![
                note_item(1, 1, 1, PitchClass::C, 4, 4, vec![], vec![], false),
                note_item(1, 1, 1, PitchClass::E, 4, 4, vec![], vec![], true),
                RawMeasureItem {
                    measure: 1,
                    voice: 2,
                    duration_divisions: 4,
                    time_modification: None,
                    kind: NoteEventKind::Backup,
                },
                note_item(1, 2, 2, PitchClass::C, 3, 4, vec![], vec![], false),
            ],
        }],
    };

    let res = import_partwise_score(&[part], &ImportPolicy::default()).ok();
    assert!(res.is_some());
    if let Some(out) = res {
        assert_eq!(out.notes.len(), 3);
        assert_eq!(out.notes[0].start_tick, 0);
        assert_eq!(out.notes[1].start_tick, 0);
        assert_eq!(out.notes[2].start_tick, 0);
    }

    let bad_backup = PartScore {
        part_id: String::from("P1"),
        measures: vec![MeasureBlock {
            number: 1,
            divisions: Some(4),
            items: vec![RawMeasureItem {
                measure: 1,
                voice: 1,
                duration_divisions: 2,
                time_modification: None,
                kind: NoteEventKind::Backup,
            }],
        }],
    };
    let err = import_partwise_score(&[bad_backup], &ImportPolicy::default()).err();
    assert_eq!(
        err,
        Some(MusicXmlImportError::NegativeCursor {
            part_id: String::from("P1"),
            measure: 1,
        })
    );
}

#[test]
fn strict_tie_and_slur_errors_and_lenient_warnings() {
    let bad_tie = PartScore {
        part_id: String::from("P1"),
        measures: vec![MeasureBlock {
            number: 1,
            divisions: Some(4),
            items: vec![note_item(
                1,
                1,
                1,
                PitchClass::D,
                4,
                4,
                vec![TieType::Stop],
                vec![SlurMark {
                    slur_type: SlurType::Stop,
                    number: 2,
                }],
                false,
            )],
        }],
    };

    let strict_err = import_partwise_score(&[bad_tie.clone()], &ImportPolicy::default()).err();
    assert!(matches!(
        strict_err,
        Some(MusicXmlImportError::UnmatchedTieStop { .. })
    ));

    let lenient = ImportPolicy {
        strict_ties: false,
        strict_slurs: false,
        ..ImportPolicy::default()
    };
    let lenient_res = import_partwise_score(&[bad_tie], &lenient).ok();
    assert!(lenient_res.is_some());
    if let Some(out) = lenient_res {
        assert_eq!(out.notes.len(), 1);
        assert_eq!(out.warnings.len(), 2);
    }
}

#[test]
fn cross_staff_disallowed_policy_returns_error() {
    let part = PartScore {
        part_id: String::from("P1"),
        measures: vec![MeasureBlock {
            number: 1,
            divisions: Some(4),
            items: vec![
                note_item(1, 1, 1, PitchClass::C, 4, 4, vec![], vec![], false),
                note_item(1, 1, 2, PitchClass::D, 4, 4, vec![], vec![], false),
            ],
        }],
    };

    let policy = ImportPolicy {
        allow_cross_staff_voice: false,
        ..ImportPolicy::default()
    };
    let err = import_partwise_score(&[part], &policy).err();
    assert!(matches!(
        err,
        Some(MusicXmlImportError::CrossStaffVoiceDisallowed { .. })
    ));
}
