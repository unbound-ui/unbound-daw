use super::{
    FretOptimizeMode, FretOptimizePolicy, GuitarTuning, TabInputEvent, TabInputNote,
    TabOptimizeError, audit_tab_plan, candidate_positions_for_pitch, optimize_tab_fingering,
    render_tab_ascii,
};

fn ev(event_index: usize, onset_tick: u64, pitches: &[u8]) -> TabInputEvent {
    let notes = pitches
        .iter()
        .enumerate()
        .map(|(i, p)| TabInputNote::simple((event_index as u64) * 100 + i as u64, *p))
        .collect();
    TabInputEvent {
        event_index,
        onset_tick,
        duration_ticks: 480,
        notes,
    }
}

#[test]
fn open_string_priority_prefers_open_c_major_scale_notes() -> Result<(), TabOptimizeError> {
    let policy = FretOptimizePolicy::default();
    let events = vec![
        ev(0, 0, &[40]),
        ev(1, 480, &[45]),
        ev(2, 960, &[50]),
        ev(3, 1440, &[55]),
        ev(4, 1920, &[59]),
        ev(5, 2400, &[64]),
    ];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(plan.summary.total_notes, 6);
    assert_eq!(plan.summary.open_string_notes, 6);
    assert_eq!(plan.summary.open_string_ratio_bp, 10_000);
    assert_eq!(plan.summary.shift_count, 0);
    assert_eq!(plan.summary.max_fret_used, 0);
    Ok(())
}

#[test]
fn closed_position_mode_avoids_open_strings() -> Result<(), TabOptimizeError> {
    let mut policy = FretOptimizePolicy::default();
    policy.mode = FretOptimizeMode::ClosedPositionOnly;
    let events = vec![ev(0, 0, &[55]), ev(1, 480, &[59]), ev(2, 960, &[64])];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(plan.summary.open_string_notes, 0);
    assert!(plan.summary.min_fret_used >= 1);
    Ok(())
}

#[test]
fn high_register_solo_mode_prefers_upper_neck() -> Result<(), TabOptimizeError> {
    let mut policy = FretOptimizePolicy::default();
    policy.mode = FretOptimizeMode::HighRegisterSolo;
    let events = vec![ev(0, 0, &[64]), ev(1, 480, &[67]), ev(2, 960, &[69])];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert!(plan.summary.min_fret_used >= 5);
    assert_eq!(plan.summary.open_string_notes, 0);
    Ok(())
}

#[test]
fn open_c_major_chord_assigns_unique_strings_within_comfort_span() -> Result<(), TabOptimizeError> {
    let policy = FretOptimizePolicy::default();
    let events = vec![ev(0, 0, &[48, 52, 55, 60, 64])];
    let plan = optimize_tab_fingering(&events, &policy)?;
    let chord = &plan.events[0];
    assert_eq!(chord.notes.len(), 5);
    assert!(chord.fretted_span <= policy.comfortable_hand_span);
    assert!(chord.open_string_count >= 2);
    for pair in chord.notes.windows(2) {
        assert!(pair[0].string_index < pair[1].string_index);
    }
    Ok(())
}

#[test]
fn candidate_positions_are_sorted_deterministically() {
    let tuning = GuitarTuning::standard_six_string();
    let positions = candidate_positions_for_pitch(&tuning, 24, 64);
    assert!(!positions.is_empty());
    assert_eq!(positions[0], (5, 0));
    for pair in positions.windows(2) {
        assert!((pair[0].1, pair[0].0) <= (pair[1].1, pair[1].0));
    }
}

#[test]
fn legato_bonus_keeps_notes_on_same_string() -> Result<(), TabOptimizeError> {
    let mut policy = FretOptimizePolicy::default();
    policy.mode = FretOptimizeMode::ClosedPositionOnly;
    policy.same_string_legato_bonus = 80;
    let events = vec![
        TabInputEvent {
            event_index: 0,
            onset_tick: 0,
            duration_ticks: 480,
            notes: vec![TabInputNote {
                note_id: 1,
                midi_pitch: 55,
                is_legato_from_prev: false,
                preferred_string: Some(2),
                preferred_fret: Some(5),
            }],
        },
        TabInputEvent {
            event_index: 1,
            onset_tick: 480,
            duration_ticks: 480,
            notes: vec![TabInputNote {
                note_id: 2,
                midi_pitch: 57,
                is_legato_from_prev: true,
                preferred_string: None,
                preferred_fret: None,
            }],
        },
    ];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(plan.events[0].notes[0].string_index, 2);
    assert_eq!(plan.events[1].notes[0].string_index, 2);
    assert_eq!(plan.events[1].notes[0].fret, 7);
    Ok(())
}

#[test]
fn position_shift_warning_emitted_for_large_jump() -> Result<(), TabOptimizeError> {
    let policy = FretOptimizePolicy::default();
    let events = vec![
        TabInputEvent {
            event_index: 0,
            onset_tick: 0,
            duration_ticks: 480,
            notes: vec![TabInputNote {
                note_id: 1,
                midi_pitch: 42,
                is_legato_from_prev: false,
                preferred_string: Some(0),
                preferred_fret: Some(2),
            }],
        },
        TabInputEvent {
            event_index: 1,
            onset_tick: 480,
            duration_ticks: 480,
            notes: vec![TabInputNote {
                note_id: 2,
                midi_pitch: 76,
                is_legato_from_prev: false,
                preferred_string: Some(5),
                preferred_fret: Some(12),
            }],
        },
    ];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(plan.shifts.len(), 1);
    assert!(plan.shifts[0].exceeds_comfortable_span);
    assert_eq!(plan.shifts[0].fret_distance, 10);
    assert!(!plan.audit_warnings.is_empty());
    let audit = audit_tab_plan(&plan);
    assert_eq!(audit.get("大跨度换把次数"), Some(&1));
    Ok(())
}

#[test]
fn drop_d_tuning_allows_low_d2() -> Result<(), TabOptimizeError> {
    let mut policy = FretOptimizePolicy::default();
    policy.tuning = GuitarTuning::drop_d_six_string();
    let events = vec![ev(0, 0, &[38]), ev(1, 480, &[45])];
    let plan = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(plan.events[0].notes[0].string_index, 0);
    assert_eq!(plan.events[0].notes[0].fret, 0);
    Ok(())
}

#[test]
fn render_tab_ascii_outputs_six_lines() -> Result<(), TabOptimizeError> {
    let policy = FretOptimizePolicy::default();
    let events = vec![ev(0, 0, &[40]), ev(1, 480, &[64])];
    let plan = optimize_tab_fingering(&events, &policy)?;
    let ascii = render_tab_ascii(&plan);
    let lines: Vec<&str> = ascii.lines().collect();
    assert_eq!(lines.len(), 6);
    assert!(lines[0].starts_with("S1|"));
    assert!(lines[5].starts_with("S6|"));
    Ok(())
}

#[test]
fn rejects_unplayable_pitch_and_invalid_inputs() {
    let policy = FretOptimizePolicy::default();
    let err_empty = optimize_tab_fingering(&[], &policy);
    assert_eq!(err_empty, Err(TabOptimizeError::EmptySequence));

    let err_low = optimize_tab_fingering(&[ev(0, 0, &[35])], &policy);
    assert!(matches!(
        err_low,
        Err(TabOptimizeError::UnplayablePitch { .. })
    ));

    let unsorted = vec![ev(0, 480, &[40]), ev(1, 240, &[45])];
    let err_unsorted = optimize_tab_fingering(&unsorted, &policy);
    assert!(matches!(
        err_unsorted,
        Err(TabOptimizeError::UnsortedOnset { .. })
    ));

    let too_many = vec![ev(0, 0, &[40, 45, 50, 55, 59, 64, 67])];
    let err_chord = optimize_tab_fingering(&too_many, &policy);
    assert!(matches!(
        err_chord,
        Err(TabOptimizeError::TooManyNotesInChord { .. })
    ));
}

#[test]
fn optimization_is_deterministic_across_runs() -> Result<(), TabOptimizeError> {
    let policy = FretOptimizePolicy::default();
    let events = vec![
        ev(0, 0, &[48, 52, 55, 60]),
        ev(1, 480, &[50, 55, 59, 62]),
        ev(2, 960, &[52, 55, 59, 64]),
        ev(3, 1440, &[48, 52, 55, 60, 64]),
    ];
    let first = optimize_tab_fingering(&events, &policy)?;
    let second = optimize_tab_fingering(&events, &policy)?;
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn rejects_invalid_tuning_and_policy() {
    let mut bad_policy = FretOptimizePolicy::default();
    bad_policy.tuning = GuitarTuning::custom("过少弦数", vec![40, 45, 50]);
    assert!(matches!(
        optimize_tab_fingering(&[ev(0, 0, &[40])], &bad_policy),
        Err(TabOptimizeError::InvalidTuning(_))
    ));

    let mut bad_span = FretOptimizePolicy::default();
    bad_span.max_chord_span = 2;
    assert!(matches!(
        optimize_tab_fingering(&[ev(0, 0, &[40])], &bad_span),
        Err(TabOptimizeError::InvalidPolicy(_))
    ));
}
