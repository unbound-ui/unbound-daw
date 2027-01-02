use super::{
    ArpConfig, ArpError, ArpOrder, ArpSequencer, ArpStepOutcome, ChordLatchState, LatchMode,
    OctaveConfig, OctaveFoldMode, StepCell, StepKind, StepMatrix, apply_chord_inversion,
    clamp_midi_note, compute_accent_velocity, compute_gate_ticks, count_following_ties,
    fold_midi_note, order_pitches,
};

#[test]
fn midi_clamp_and_fold_modes() {
    assert_eq!(clamp_midi_note(-10), 0);
    assert_eq!(clamp_midi_note(60), 60);
    assert_eq!(clamp_midi_note(140), 127);

    assert_eq!(fold_midi_note(-12, OctaveFoldMode::FoldOctave), 0);
    assert_eq!(fold_midi_note(-1, OctaveFoldMode::FoldOctave), 11);
    assert_eq!(fold_midi_note(128, OctaveFoldMode::FoldOctave), 116);
    assert_eq!(fold_midi_note(139, OctaveFoldMode::FoldOctave), 127);

    assert_eq!(fold_midi_note(-5, OctaveFoldMode::Mirror), 5);
    assert_eq!(fold_midi_note(130, OctaveFoldMode::Mirror), 124);
    assert_eq!(fold_midi_note(64, OctaveFoldMode::Mirror), 64);
}

#[test]
fn all_play_orders() {
    let sorted = vec![60, 64, 67, 72];
    let played = vec![67, 60, 72, 64];

    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::Up),
        vec![60, 64, 67, 72]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::Down),
        vec![72, 67, 64, 60]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::UpDownInclusive),
        vec![60, 64, 67, 72, 72, 67, 64, 60]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::UpDownExclusive),
        vec![60, 64, 67, 72, 67, 64]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::AsPlayed),
        vec![67, 60, 72, 64]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::Converge),
        vec![60, 72, 64, 67]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::Diverge),
        vec![64, 67, 60, 72]
    );
    assert_eq!(
        order_pitches(&sorted, &played, ArpOrder::Chord),
        vec![60, 64, 67, 72]
    );
}

#[test]
fn chord_inversion_positive_and_negative() {
    let triad = vec![60, 64, 67];
    assert_eq!(
        apply_chord_inversion(&triad, 0, OctaveFoldMode::Clamp),
        vec![60, 64, 67]
    );
    assert_eq!(
        apply_chord_inversion(&triad, 1, OctaveFoldMode::Clamp),
        vec![64, 67, 72]
    );
    assert_eq!(
        apply_chord_inversion(&triad, 2, OctaveFoldMode::Clamp),
        vec![67, 72, 76]
    );
    assert_eq!(
        apply_chord_inversion(&triad, -1, OctaveFoldMode::Clamp),
        vec![55, 60, 64]
    );
}

#[test]
fn octave_expansion_respects_span_and_fold() {
    let cfg = OctaveConfig {
        span: 3,
        base_offset: 0,
        inversion: 0,
        fold_mode: OctaveFoldMode::FoldOctave,
    };
    let expanded = cfg.expand_notes(&[100, 104]);
    assert_eq!(expanded, vec![100, 104, 112, 116, 124, 116]);
}

#[test]
fn latch_off_and_pedal_behavior() {
    let mut state = ChordLatchState::new(LatchMode::Off);
    assert_eq!(state.note_on(60, 100), Ok(()));
    assert_eq!(state.note_on(64, 90), Ok(()));
    assert_eq!(state.active_sorted(), vec![60, 64]);

    assert_eq!(state.note_off(60), Ok(()));
    assert_eq!(state.active_sorted(), vec![64]);

    state.set_pedal(true);
    assert_eq!(state.note_off(64), Ok(()));
    assert_eq!(state.active_sorted(), vec![64]);

    state.set_pedal(false);
    assert!(state.is_empty());
}

#[test]
fn latch_replaces_chord_after_all_released() {
    let mut state = ChordLatchState::new(LatchMode::Latch);
    assert_eq!(state.note_on(64, 90), Ok(()));
    assert_eq!(state.note_on(60, 100), Ok(()));
    assert_eq!(state.note_off(64), Ok(()));
    assert_eq!(state.note_off(60), Ok(()));
    assert_eq!(state.active_sorted(), vec![60, 64]);
    assert_eq!(state.active_as_played(), vec![64, 60]);

    assert_eq!(state.note_on(67, 110), Ok(()));
    assert_eq!(state.active_sorted(), vec![67]);
    assert_eq!(state.velocity_of(67), Some(110));
}

#[test]
fn latch_hold_and_add_modes() {
    let mut hold = ChordLatchState::new(LatchMode::Hold);
    assert_eq!(hold.note_on(60, 100), Ok(()));
    assert_eq!(hold.note_off(60), Ok(()));
    assert_eq!(hold.note_on(64, 100), Ok(()));
    assert_eq!(hold.active_sorted(), vec![60, 64]);

    let mut add = ChordLatchState::new(LatchMode::Add);
    assert_eq!(add.note_on(60, 100), Ok(()));
    assert_eq!(add.note_off(60), Ok(()));
    assert_eq!(add.note_on(64, 100), Ok(()));
    assert_eq!(add.active_sorted(), vec![60, 64]);
    assert_eq!(add.note_on(60, 100), Ok(()));
    assert_eq!(add.active_sorted(), vec![64]);
    assert_eq!(add.len(), 1);

    let snap = add.snapshot();
    assert_eq!(snap.mode, LatchMode::Add);
    assert_eq!(snap.sorted_notes, vec![64]);
}

#[test]
fn validation_errors_use_chinese() {
    let empty = StepMatrix::new(Vec::new());
    assert_eq!(empty, Err(ArpError::EmptyStepMatrix));
    let err_text = ArpError::EmptyStepMatrix.to_string();
    assert!(err_text.contains("步进矩阵"));

    let bad_gate = StepCell {
        kind: StepKind::Note,
        gate_percent: 250,
        accent_offset: 0,
        octave_shift: 0,
        velocity_override: None,
    };
    assert_eq!(
        bad_gate.validate(),
        Err(ArpError::InvalidGatePercent {
            actual: 250,
            max: 200
        })
    );

    let bad_span = OctaveConfig {
        span: 0,
        ..OctaveConfig::default()
    };
    assert_eq!(
        bad_span.validate(),
        Err(ArpError::InvalidOctaveSpan { actual: 0, max: 8 })
    );

    let mut state = ChordLatchState::new(LatchMode::Off);
    assert_eq!(
        state.note_on(128, 100),
        Err(ArpError::InvalidMidiNote { actual: 128 })
    );
    assert_eq!(
        state.note_on(60, 128),
        Err(ArpError::InvalidVelocity { actual: 128 })
    );
}

#[test]
fn gate_accent_and_tie_matrix_sequence() {
    let mut accented = StepCell::note_default();
    accented.gate_percent = 50;
    accented.accent_offset = 25;

    let mut shifted = StepCell::note_default();
    shifted.gate_percent = 100;
    shifted.octave_shift = 1;

    let matrix = StepMatrix::new(vec![accented, StepCell::tie(), StepCell::rest(), shifted])
        .unwrap_or_else(|_| StepMatrix { steps: Vec::new() });
    assert_eq!(matrix.len(), 4);
    assert_eq!(matrix.rest_count(), 1);
    assert_eq!(matrix.tie_count(), 1);
    assert_eq!(matrix.note_count(), 2);

    assert_eq!(compute_gate_ticks(480, 50), 240);
    assert_eq!(compute_accent_velocity(110, 25), 127);
    assert_eq!(compute_accent_velocity(20, -40), 0);
    assert_eq!(count_following_ties(&matrix, 0, 480), (1, 480));

    let cfg = ArpConfig {
        order: ArpOrder::Up,
        octave: OctaveConfig::default(),
        latch_mode: LatchMode::Hold,
        step_ticks: 480,
        base_velocity: 100,
        matrix,
    };

    let mut seq = match ArpSequencer::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(seq.latch_mut().note_on(60, 100), Ok(()));
    assert_eq!(seq.latch_mut().note_on(64, 100), Ok(()));

    let outcomes = match seq.run_steps(4) {
        Ok(list) => list,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(outcomes.len(), 4);
    match &outcomes[0] {
        ArpStepOutcome::Play {
            step_index,
            notes,
            tie_count,
        } => {
            assert_eq!(*step_index, 0);
            assert_eq!(*tie_count, 1);
            assert_eq!(notes.len(), 1);
            assert_eq!(notes[0].note, 60);
            assert_eq!(notes[0].velocity, 125);
            assert_eq!(notes[0].start_tick, 0);
            assert_eq!(notes[0].duration_ticks, 720);
        }
        other => assert!(matches!(other, ArpStepOutcome::Play { .. })),
    }
    match &outcomes[1] {
        ArpStepOutcome::Tie {
            step_index,
            start_tick,
            extended_ticks,
        } => {
            assert_eq!(*step_index, 1);
            assert_eq!(*start_tick, 480);
            assert_eq!(*extended_ticks, 480);
        }
        other => assert!(matches!(other, ArpStepOutcome::Tie { .. })),
    }
    match &outcomes[2] {
        ArpStepOutcome::Rest {
            step_index,
            start_tick,
        } => {
            assert_eq!(*step_index, 2);
            assert_eq!(*start_tick, 960);
        }
        other => assert!(matches!(other, ArpStepOutcome::Rest { .. })),
    }
    match &outcomes[3] {
        ArpStepOutcome::Play {
            step_index,
            notes,
            tie_count,
        } => {
            assert_eq!(*step_index, 3);
            assert_eq!(*tie_count, 0);
            assert_eq!(notes.len(), 1);
            assert_eq!(notes[0].note, 76);
            assert_eq!(notes[0].velocity, 100);
            assert_eq!(notes[0].start_tick, 1440);
            assert_eq!(notes[0].duration_ticks, 480);
        }
        other => assert!(matches!(other, ArpStepOutcome::Play { .. })),
    }
}

#[test]
fn chord_mode_and_empty_silent_step() {
    let matrix =
        StepMatrix::uniform_notes(2, 75).unwrap_or_else(|_| StepMatrix { steps: Vec::new() });
    let cfg = ArpConfig {
        order: ArpOrder::Chord,
        octave: OctaveConfig {
            span: 2,
            base_offset: 0,
            inversion: 0,
            fold_mode: OctaveFoldMode::Clamp,
        },
        latch_mode: LatchMode::Hold,
        step_ticks: 240,
        base_velocity: 90,
        matrix,
    };

    let mut seq = match ArpSequencer::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    let first = seq.advance_step();
    assert!(matches!(
        first,
        Ok(ArpStepOutcome::Silent {
            step_index: 0,
            start_tick: 0
        })
    ));

    assert_eq!(seq.latch_mut().note_on(60, 90), Ok(()));
    assert_eq!(seq.latch_mut().note_on(64, 90), Ok(()));
    match seq.advance_step() {
        Ok(ArpStepOutcome::Play { notes, .. }) => {
            assert_eq!(notes.len(), 4);
            let pitches: Vec<u8> = notes.iter().map(|n| n.note).collect();
            assert_eq!(pitches, vec![60, 64, 72, 76]);
            assert_eq!(notes[0].duration_ticks, 180);
        }
        _ => assert!(false),
    }

    seq.reset_transport();
    assert_eq!(seq.current_tick(), 0);
    assert_eq!(seq.step_cursor(), 0);
    assert_eq!(seq.pattern_cursor(), 0);
}
