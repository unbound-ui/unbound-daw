use super::{
    AccidentalColumnError, AccidentalKind, AccidentalLayoutConfig, AccidentalReason,
    AccidentalVisibility, MeasureAccidentalInput, ScoreNoteInput, SpellingMode,
    build_accidental_layout, key_signature_alter,
};

fn note(
    note_id: u64,
    measure_index: u32,
    tick_in_measure: u32,
    voice_index: u8,
    diatonic_step: i16,
    alter: i8,
) -> ScoreNoteInput {
    ScoreNoteInput {
        note_id,
        measure_index,
        tick_in_measure,
        duration_ticks: 480,
        voice_index,
        staff_index: 0,
        diatonic_step,
        alter,
        is_tied_from_prev: false,
        tied_from_note_id: None,
        force_cautionary: false,
    }
}

#[test]
fn key_signature_mapping_matches_circle_of_fifths() {
    assert_eq!(key_signature_alter(0, 31), 0);
    assert_eq!(key_signature_alter(1, 31), 1);
    assert_eq!(key_signature_alter(2, 28), 1);
    assert_eq!(key_signature_alter(-1, 34), -1);
    assert_eq!(key_signature_alter(-3, 30), -1);
    assert_eq!(key_signature_alter(-3, 32), 0);
    assert_eq!(key_signature_alter(7, 34), 1);
    assert_eq!(key_signature_alter(-7, 31), -1);
}

#[test]
fn in_measure_same_octave_scope_hides_repeated_alteration() {
    let measures = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 0,
        notes: vec![
            note(1, 1, 0, 1, 31, 1),
            note(2, 1, 480, 1, 31, 1),
            note(3, 1, 960, 1, 31, 0),
            note(4, 1, 1440, 1, 31, 0),
        ],
    }];
    let plan = build_accidental_layout(&measures, &AccidentalLayoutConfig::modern_default())
        .ok()
        .or_else(|| None);
    assert!(plan.is_some());
    let plan = match plan {
        Some(p) => p,
        None => return,
    };

    assert_eq!(
        plan.resolved_notes.get(&1).map(|n| n.visibility),
        Some(AccidentalVisibility::Standard)
    );
    assert_eq!(
        plan.resolved_notes.get(&1).map(|n| n.kind),
        Some(AccidentalKind::Sharp)
    );
    assert_eq!(
        plan.resolved_notes.get(&2).map(|n| n.visibility),
        Some(AccidentalVisibility::Hidden)
    );
    assert_eq!(
        plan.resolved_notes.get(&3).map(|n| n.visibility),
        Some(AccidentalVisibility::Standard)
    );
    assert_eq!(
        plan.resolved_notes.get(&3).map(|n| n.kind),
        Some(AccidentalKind::Natural)
    );
    assert_eq!(
        plan.resolved_notes.get(&4).map(|n| n.visibility),
        Some(AccidentalVisibility::Hidden)
    );
    assert_eq!(plan.total_overlap_count, 0);
}

#[test]
fn cross_measure_cautionary_natural_appears_within_window() {
    let measures = vec![
        MeasureAccidentalInput {
            measure_index: 1,
            key_fifths: 0,
            notes: vec![note(1, 1, 0, 1, 31, 1)],
        },
        MeasureAccidentalInput {
            measure_index: 2,
            key_fifths: 0,
            notes: vec![note(2, 2, 0, 1, 31, 0)],
        },
    ];
    let config = AccidentalLayoutConfig::modern_default();
    let plan = build_accidental_layout(&measures, &config);
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    let n2 = plan.resolved_notes.get(&2);
    assert_eq!(
        n2.map(|n| n.visibility),
        Some(AccidentalVisibility::CautionaryParenthesized)
    );
    assert_eq!(
        n2.map(|n| n.reason),
        Some(AccidentalReason::CrossMeasureCautionary)
    );
    assert_eq!(plan.cautionary_count, 1);
}

#[test]
fn modern_vs_classical_octave_courtesy_difference() {
    let measures = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 0,
        notes: vec![note(1, 1, 0, 1, 31, 1), note(2, 1, 480, 1, 38, 0)],
    }];
    let modern_plan = build_accidental_layout(&measures, &AccidentalLayoutConfig::modern_default());
    let classical_plan =
        build_accidental_layout(&measures, &AccidentalLayoutConfig::classical_default());
    assert!(modern_plan.is_ok());
    assert!(classical_plan.is_ok());

    if let (Ok(mp), Ok(cp)) = (modern_plan, classical_plan) {
        assert_eq!(mp.spelling_mode, SpellingMode::Modern);
        assert_eq!(cp.spelling_mode, SpellingMode::Classical);
        assert_eq!(
            mp.resolved_notes.get(&2).map(|n| n.visibility),
            Some(AccidentalVisibility::Hidden)
        );
        assert_eq!(
            cp.resolved_notes.get(&2).map(|n| n.visibility),
            Some(AccidentalVisibility::CautionaryParenthesized)
        );
        assert_eq!(
            cp.resolved_notes.get(&2).map(|n| n.reason),
            Some(AccidentalReason::InMeasureOctaveReminder)
        );
    }
}

#[test]
fn tied_note_stays_hidden_and_rearticulation_gets_courtesy() {
    let mut tied = note(2, 2, 0, 1, 31, 1);
    tied.is_tied_from_prev = true;
    tied.tied_from_note_id = Some(1);

    let measures = vec![
        MeasureAccidentalInput {
            measure_index: 1,
            key_fifths: 0,
            notes: vec![note(1, 1, 0, 1, 31, 1)],
        },
        MeasureAccidentalInput {
            measure_index: 2,
            key_fifths: 0,
            notes: vec![tied, note(3, 2, 480, 1, 31, 0)],
        },
    ];
    let plan = build_accidental_layout(&measures, &AccidentalLayoutConfig::modern_default());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(
            p.resolved_notes.get(&2).map(|n| n.visibility),
            Some(AccidentalVisibility::Hidden)
        );
        assert_eq!(
            p.resolved_notes.get(&3).map(|n| n.visibility),
            Some(AccidentalVisibility::CautionaryParenthesized)
        );
        assert_eq!(
            p.resolved_notes.get(&3).map(|n| n.reason),
            Some(AccidentalReason::PostTieRearticulation)
        );
    }
}

#[test]
fn multi_voice_conflict_emits_cautionary_reminder() {
    let measures = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 0,
        notes: vec![note(1, 1, 0, 1, 31, 1), note(2, 1, 480, 2, 38, 0)],
    }];
    let plan = build_accidental_layout(&measures, &AccidentalLayoutConfig::modern_default());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(
            p.resolved_notes.get(&2).map(|n| n.visibility),
            Some(AccidentalVisibility::CautionaryParenthesized)
        );
        assert_eq!(
            p.resolved_notes.get(&2).map(|n| n.reason),
            Some(AccidentalReason::MultiVoiceConflictReminder)
        );
    }
}

#[test]
fn dense_cluster_chord_packs_multiple_columns_with_zero_overlap() {
    let measures = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 0,
        notes: vec![
            note(1, 1, 0, 1, 34, -1),
            note(2, 1, 0, 1, 33, 1),
            note(3, 1, 0, 1, 32, -2),
            note(4, 1, 0, 1, 31, 1),
            note(5, 1, 0, 2, 30, 2),
        ],
    }];
    let plan = build_accidental_layout(&measures, &AccidentalLayoutConfig::modern_default());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.chord_plans.len(), 1);
        let chord = &p.chord_plans[0];
        assert!(chord.column_count >= 2);
        assert!(chord.has_second_interval_cluster);
        assert_eq!(chord.voice_count, 2);
        assert_eq!(chord.overlap_count, 0);
        assert_eq!(p.total_overlap_count, 0);
        assert!(chord.total_left_clearance_milli_sp > 2000);
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let err_empty = build_accidental_layout(&[], &AccidentalLayoutConfig::modern_default());
    assert_eq!(err_empty.err(), Some(AccidentalColumnError::EmptyMeasures));
    assert_eq!(
        AccidentalColumnError::EmptyMeasures.to_string(),
        "小节列表不能为空"
    );

    let bad_fifths = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 9,
        notes: vec![],
    }];
    let err_fifths =
        build_accidental_layout(&bad_fifths, &AccidentalLayoutConfig::modern_default());
    assert!(matches!(
        err_fifths,
        Err(AccidentalColumnError::InvalidFifths { fifths: 9 })
    ));

    let mut bad_tie = note(2, 1, 480, 1, 31, 1);
    bad_tie.is_tied_from_prev = true;
    bad_tie.tied_from_note_id = Some(999);
    let bad_tie_measures = vec![MeasureAccidentalInput {
        measure_index: 1,
        key_fifths: 0,
        notes: vec![bad_tie],
    }];
    let err_tie =
        build_accidental_layout(&bad_tie_measures, &AccidentalLayoutConfig::modern_default());
    assert!(matches!(
        err_tie,
        Err(AccidentalColumnError::InvalidTieReference {
            note_id: 2,
            tied_from_note_id: 999
        })
    ));
}
