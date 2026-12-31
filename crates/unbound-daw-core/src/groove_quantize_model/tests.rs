use super::{
    DEFAULT_MAX_HISTORY, DEFAULT_PPQ, GrooveQuantizeCommand, GrooveQuantizeError,
    GrooveQuantizeSession, GrooveQuantizeState, GrooveTemplate, MAX_MICRO_OFFSET_TICKS,
    MAX_TEMPLATE_NAME_CHARS, MAX_VELOCITY_OFFSET, MIN_VELOCITY_OFFSET, MidiNoteEvent, QuantizeGrid,
    TEMPLATE_STEP_COUNT,
};

#[test]
fn grid_enum_covers_quarter_to_sixty_fourth_triplet() -> Result<(), GrooveQuantizeError> {
    assert_eq!(QuantizeGrid::ALL.len(), 10);
    let expected = [
        (QuantizeGrid::Quarter, "1/4", 4, 480),
        (QuantizeGrid::QuarterTriplet, "1/4T", 6, 320),
        (QuantizeGrid::Eighth, "1/8", 8, 240),
        (QuantizeGrid::EighthTriplet, "1/8T", 12, 160),
        (QuantizeGrid::Sixteenth, "1/16", 16, 120),
        (QuantizeGrid::SixteenthTriplet, "1/16T", 24, 80),
        (QuantizeGrid::ThirtySecond, "1/32", 32, 60),
        (QuantizeGrid::ThirtySecondTriplet, "1/32T", 48, 40),
        (QuantizeGrid::SixtyFourth, "1/64", 64, 30),
        (QuantizeGrid::SixtyFourthTriplet, "1/64T", 96, 20),
    ];

    for (grid, label, steps, ticks) in expected {
        assert_eq!(grid.label(), label);
        assert_eq!(grid.steps_per_bar(), steps);
        assert_eq!(grid.ticks(DEFAULT_PPQ)?, ticks);
    }
    Ok(())
}

#[test]
fn grid_ticks_reject_invalid_or_too_fine_ppq() {
    let invalid_low = QuantizeGrid::Quarter.ticks(10);
    assert_eq!(
        invalid_low,
        Err(GrooveQuantizeError::InvalidPpq { ppq: 10 })
    );

    let invalid_high = QuantizeGrid::Quarter.ticks(10_000);
    assert_eq!(
        invalid_high,
        Err(GrooveQuantizeError::InvalidPpq { ppq: 10_000 })
    );

    let finest_valid = QuantizeGrid::SixtyFourthTriplet.ticks(24);
    assert_eq!(finest_valid, Ok(1));
}

#[test]
fn straight_quantization_snaps_notes_deterministically() -> Result<(), GrooveQuantizeError> {
    let state = GrooveQuantizeState::default();
    let notes = [
        MidiNoteEvent {
            id: 1,
            pitch: 60,
            start_tick: 15,
            duration_ticks: 120,
            velocity: 100,
        },
        MidiNoteEvent {
            id: 2,
            pitch: 64,
            start_tick: 138,
            duration_ticks: 120,
            velocity: 92,
        },
    ];

    let quantized = state.quantize_events(&notes, DEFAULT_PPQ)?;
    assert_eq!(quantized.len(), 2);
    assert_eq!(quantized[0].start_tick, 0);
    assert_eq!(quantized[0].velocity, 100);
    assert_eq!(quantized[1].start_tick, 120);
    assert_eq!(quantized[1].velocity, 92);
    Ok(())
}

#[test]
fn swing_ratio_shifts_odd_steps_monotonically() -> Result<(), GrooveQuantizeError> {
    let note = MidiNoteEvent {
        id: 7,
        pitch: 42,
        start_tick: 120,
        duration_ticks: 60,
        velocity: 88,
    };

    let state_0 = GrooveQuantizeState {
        swing_percent: 0.0,
        ..GrooveQuantizeState::default()
    };
    let state_50 = GrooveQuantizeState {
        swing_percent: 50.0,
        ..GrooveQuantizeState::default()
    };
    let state_100 = GrooveQuantizeState {
        swing_percent: 100.0,
        ..GrooveQuantizeState::default()
    };

    let q0 = state_0.quantize_note(&note, DEFAULT_PPQ)?;
    let q50 = state_50.quantize_note(&note, DEFAULT_PPQ)?;
    let q100 = state_100.quantize_note(&note, DEFAULT_PPQ)?;

    assert_eq!(q0.start_tick, 120);
    assert_eq!(q50.start_tick, 150);
    assert_eq!(q100.start_tick, 180);

    let even_note = MidiNoteEvent {
        start_tick: 240,
        ..note
    };
    assert_eq!(
        state_100.quantize_note(&even_note, DEFAULT_PPQ)?.start_tick,
        240
    );
    Ok(())
}

#[test]
fn template_velocity_and_micro_offset_apply_and_clamp() -> Result<(), GrooveQuantizeError> {
    let mut template = GrooveTemplate::straight();
    template.active_steps = 4;
    template.velocity_offsets[0] = 50;
    template.velocity_offsets[1] = -90;
    template.timing_offsets_ticks[0] = -10;
    template.timing_offsets_ticks[1] = 15;

    let state = GrooveQuantizeState {
        grid: QuantizeGrid::Sixteenth,
        swing_percent: 0.0,
        strength_percent: 100.0,
        velocity_strength_percent: 100.0,
        template,
    };

    let notes = [
        MidiNoteEvent {
            id: 10,
            pitch: 36,
            start_tick: 4,
            duration_ticks: 100,
            velocity: 110,
        },
        MidiNoteEvent {
            id: 11,
            pitch: 38,
            start_tick: 120,
            duration_ticks: 100,
            velocity: 30,
        },
        MidiNoteEvent {
            id: 12,
            pitch: 36,
            start_tick: 480,
            duration_ticks: 100,
            velocity: 90,
        },
    ];

    let result = state.quantize_events(&notes, DEFAULT_PPQ)?;
    assert_eq!(result[0].start_tick, 0);
    assert_eq!(result[0].velocity, 127);
    assert_eq!(result[1].start_tick, 135);
    assert_eq!(result[1].velocity, 1);
    assert_eq!(result[2].start_tick, 470);
    assert_eq!(result[2].velocity, 127);
    Ok(())
}

#[test]
fn partial_strength_blends_timing_and_velocity() -> Result<(), GrooveQuantizeError> {
    let mut template = GrooveTemplate::straight();
    template.velocity_offsets[0] = 20;
    template.timing_offsets_ticks[0] = 0;

    let state = GrooveQuantizeState {
        grid: QuantizeGrid::Sixteenth,
        swing_percent: 0.0,
        strength_percent: 50.0,
        velocity_strength_percent: 50.0,
        template,
    };

    let note = MidiNoteEvent {
        id: 21,
        pitch: 60,
        start_tick: 40,
        duration_ticks: 120,
        velocity: 80,
    };

    let quantized = state.quantize_note(&note, DEFAULT_PPQ)?;
    assert_eq!(quantized.start_tick, 20);
    assert_eq!(quantized.velocity, 90);
    Ok(())
}

#[test]
fn validation_rejects_bad_parameters_with_chinese_messages() {
    let bad_swing = GrooveQuantizeState {
        swing_percent: 101.0,
        ..GrooveQuantizeState::default()
    };
    let err_swing = bad_swing.validate();
    assert!(matches!(
        err_swing,
        Err(GrooveQuantizeError::InvalidSwingPercent { .. })
    ));
    if let Err(err) = err_swing {
        assert!(err.to_string().contains("摇摆比例无效"));
    }

    let nan_strength = GrooveQuantizeState {
        strength_percent: f32::NAN,
        ..GrooveQuantizeState::default()
    };
    let err_strength = nan_strength.validate();
    assert!(matches!(
        err_strength,
        Err(GrooveQuantizeError::InvalidStrengthPercent { .. })
    ));
    if let Err(err) = err_strength {
        assert!(err.to_string().contains("节奏量化强度无效"));
    }

    let mut bad_template = GrooveTemplate::straight();
    bad_template.name = String::from("   ");
    assert_eq!(
        bad_template.validate(),
        Err(GrooveQuantizeError::EmptyTemplateName)
    );

    bad_template.name = "律".repeat(MAX_TEMPLATE_NAME_CHARS + 1);
    assert!(matches!(
        bad_template.validate(),
        Err(GrooveQuantizeError::TemplateNameTooLong { .. })
    ));

    bad_template.name = String::from("合法模板");
    bad_template.active_steps = TEMPLATE_STEP_COUNT + 1;
    assert!(matches!(
        bad_template.validate(),
        Err(GrooveQuantizeError::InvalidActiveSteps { .. })
    ));

    bad_template.active_steps = TEMPLATE_STEP_COUNT;
    bad_template.velocity_offsets[2] = MAX_VELOCITY_OFFSET + 1;
    assert!(matches!(
        bad_template.validate(),
        Err(GrooveQuantizeError::VelocityOffsetOutOfRange { step: 2, .. })
    ));

    bad_template.velocity_offsets[2] = MIN_VELOCITY_OFFSET - 1;
    assert!(matches!(
        bad_template.validate(),
        Err(GrooveQuantizeError::VelocityOffsetOutOfRange { step: 2, .. })
    ));

    bad_template.velocity_offsets[2] = 0;
    bad_template.timing_offsets_ticks[3] = MAX_MICRO_OFFSET_TICKS + 1;
    assert!(matches!(
        bad_template.validate(),
        Err(GrooveQuantizeError::TimingOffsetOutOfRange { step: 3, .. })
    ));
}

#[test]
fn midi_note_validation_rejects_invalid_events() {
    let state = GrooveQuantizeState::default();

    let bad_pitch = MidiNoteEvent {
        id: 1,
        pitch: 128,
        start_tick: 0,
        duration_ticks: 120,
        velocity: 100,
    };
    assert_eq!(
        state.quantize_note(&bad_pitch, DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidMidiPitch {
            note_id: 1,
            pitch: 128,
        })
    );

    let bad_duration = MidiNoteEvent {
        id: 2,
        pitch: 60,
        start_tick: 0,
        duration_ticks: 0,
        velocity: 100,
    };
    assert_eq!(
        state.quantize_note(&bad_duration, DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidMidiDuration { note_id: 2 })
    );

    let bad_velocity = MidiNoteEvent {
        id: 3,
        pitch: 60,
        start_tick: 0,
        duration_ticks: 120,
        velocity: 0,
    };
    assert_eq!(
        state.quantize_note(&bad_velocity, DEFAULT_PPQ),
        Err(GrooveQuantizeError::InvalidMidiVelocity {
            note_id: 3,
            velocity: 0,
        })
    );
}

#[test]
fn preset_templates_validate_cleanly() -> Result<(), GrooveQuantizeError> {
    GrooveTemplate::straight().validate()?;
    GrooveTemplate::classic_swing_16th().validate()?;
    GrooveTemplate::laid_back_pocket().validate()?;
    Ok(())
}

#[test]
fn session_undo_redo_is_atomic_and_rejects_invalid_commands() -> Result<(), GrooveQuantizeError> {
    let mut session = GrooveQuantizeSession::with_default_history(GrooveQuantizeState::default())?;
    assert!(!session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(session.revision(), 0);

    let applied_grid = session.apply(GrooveQuantizeCommand::SetGrid(QuantizeGrid::Eighth))?;
    assert!(applied_grid);
    assert_eq!(session.revision(), 1);
    assert_eq!(session.undo_len(), 1);

    let noop_grid = session.apply(GrooveQuantizeCommand::SetGrid(QuantizeGrid::Eighth))?;
    assert!(!noop_grid);
    assert_eq!(session.revision(), 1);
    assert_eq!(session.undo_len(), 1);

    let applied_swing = session.apply(GrooveQuantizeCommand::SetSwingPercent(62.5))?;
    assert!(applied_swing);
    assert_eq!(session.revision(), 2);

    let failed = session.apply(GrooveQuantizeCommand::SetStepTimingOffset {
        step: 1,
        offset_ticks: MAX_MICRO_OFFSET_TICKS + 50,
    });
    assert!(matches!(
        failed,
        Err(GrooveQuantizeError::TimingOffsetOutOfRange { step: 1, .. })
    ));
    assert_eq!(session.revision(), 2);
    assert_eq!(session.state().swing_percent, 62.5);
    assert_eq!(session.undo_len(), 2);
    assert_eq!(session.redo_len(), 0);

    assert!(session.undo()?);
    assert_eq!(session.state().swing_percent, 0.0);
    assert_eq!(session.state().grid, QuantizeGrid::Eighth);
    assert_eq!(session.revision(), 3);
    assert_eq!(session.redo_len(), 1);

    let failed_after_undo = session.apply(GrooveQuantizeCommand::SetSwingPercent(-1.0));
    assert!(failed_after_undo.is_err());
    assert_eq!(session.redo_len(), 1);
    assert_eq!(session.revision(), 3);

    assert!(session.redo()?);
    assert_eq!(session.state().swing_percent, 62.5);
    assert_eq!(session.revision(), 4);
    assert_eq!(session.redo_len(), 0);

    assert!(!session.redo()?);
    assert_eq!(session.revision(), 4);
    Ok(())
}

#[test]
fn session_history_respects_max_capacity() -> Result<(), GrooveQuantizeError> {
    let mut session = GrooveQuantizeSession::new(GrooveQuantizeState::default(), 2)?;
    assert!(session.apply(GrooveQuantizeCommand::SetSwingPercent(10.0))?);
    assert!(session.apply(GrooveQuantizeCommand::SetSwingPercent(20.0))?);
    assert!(session.apply(GrooveQuantizeCommand::SetSwingPercent(30.0))?);

    assert_eq!(session.undo_len(), 2);
    assert!(session.undo()?);
    assert_eq!(session.state().swing_percent, 20.0);
    assert!(session.undo()?);
    assert_eq!(session.state().swing_percent, 10.0);
    assert!(!session.undo()?);

    let invalid_session = GrooveQuantizeSession::new(GrooveQuantizeState::default(), 0);
    assert!(matches!(
        invalid_session,
        Err(GrooveQuantizeError::InvalidMaxHistory { max_history: 0, .. })
    ));
    let _ = DEFAULT_MAX_HISTORY;
    Ok(())
}

#[test]
fn session_step_edits_and_reset_template_work() -> Result<(), GrooveQuantizeError> {
    let mut session = GrooveQuantizeSession::with_default_history(GrooveQuantizeState::default())?;
    assert!(session.apply(GrooveQuantizeCommand::SetActiveSteps(8))?);
    let out_of_range =
        session.apply(GrooveQuantizeCommand::SetStepVelocityOffset { step: 8, offset: 5 });
    assert_eq!(
        out_of_range,
        Err(GrooveQuantizeError::StepIndexOutOfRange {
            step: 8,
            active_steps: 8,
        })
    );

    assert!(session.apply(GrooveQuantizeCommand::SetStepVelocityOffset {
        step: 3,
        offset: -15,
    })?);
    assert_eq!(session.state().template.velocity_offset_at(3), -15);
    assert_eq!(session.state().template.velocity_offset_at(11), -15);

    assert!(session.apply(GrooveQuantizeCommand::ResetTemplate)?);
    assert_eq!(session.state().template, GrooveTemplate::straight());

    assert!(session.undo()?);
    assert_eq!(session.state().template.active_steps, 8);
    assert_eq!(session.state().template.velocity_offset_at(3), -15);
    Ok(())
}
