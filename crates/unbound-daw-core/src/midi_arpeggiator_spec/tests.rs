use super::*;

fn default_config(mode: ArpMode, total_steps: usize) -> ArpConfig {
    ArpConfig {
        mode,
        rate: ArpRate::Sixteenth,
        octaves: 1,
        gate_ratio_permille: 500,
        ratchet_count: 1,
        ratchet_velocity_decay_permille: 1000,
        swing_permille: 500,
        channel: 0,
        seed: 0x1234_5678_9ABC_DEF0,
        start_tick: 0,
        total_steps,
    }
}

fn c_major_triad() -> Vec<ArpInputNote> {
    vec![
        ArpInputNote {
            note: 67,
            velocity: 100,
        },
        ArpInputNote {
            note: 60,
            velocity: 90,
        },
        ArpInputNote {
            note: 64,
            velocity: 95,
        },
    ]
}

fn extract_notes(events: &[ArpNoteEvent]) -> Vec<u8> {
    events.iter().map(|event| event.note).collect()
}

#[test]
fn ppq_rate_divisions_align_to_960() {
    assert_eq!(ARP_PPQ, 960);
    assert_eq!(ArpRate::Quarter.step_ticks(), 960);
    assert_eq!(ArpRate::Eighth.step_ticks(), 480);
    assert_eq!(ArpRate::EighthTriplet.step_ticks(), 320);
    assert_eq!(ArpRate::Sixteenth.step_ticks(), 240);
    assert_eq!(ArpRate::SixteenthTriplet.step_ticks(), 160);
    assert_eq!(ArpRate::ThirtySecond.step_ticks(), 120);
    assert_eq!(ArpRate::ThirtySecondTriplet.step_ticks(), 80);
    assert_eq!(ArpRate::SixtyFourth.step_ticks(), 60);
}

#[test]
fn up_and_down_modes_sort_and_wrap() -> Result<(), ArpError> {
    let notes = c_major_triad();
    let up = render_arpeggiator_events(&notes, &default_config(ArpMode::Up, 6))?;
    assert_eq!(extract_notes(&up), vec![60, 64, 67, 60, 64, 67]);

    let down = render_arpeggiator_events(&notes, &default_config(ArpMode::Down, 6))?;
    assert_eq!(extract_notes(&down), vec![67, 64, 60, 67, 64, 60]);
    Ok(())
}

#[test]
fn up_down_mode_omits_duplicate_turnaround_notes() -> Result<(), ArpError> {
    let notes = c_major_triad();
    let up_down = render_arpeggiator_events(&notes, &default_config(ArpMode::UpDown, 8))?;
    assert_eq!(
        extract_notes(&up_down),
        vec![60, 64, 67, 64, 60, 64, 67, 64]
    );
    Ok(())
}

#[test]
fn converge_and_diverge_modes_match_expected_orders() -> Result<(), ArpError> {
    let notes = vec![
        ArpInputNote {
            note: 60,
            velocity: 100,
        },
        ArpInputNote {
            note: 64,
            velocity: 100,
        },
        ArpInputNote {
            note: 67,
            velocity: 100,
        },
        ArpInputNote {
            note: 71,
            velocity: 100,
        },
        ArpInputNote {
            note: 74,
            velocity: 100,
        },
    ];
    let converge = render_arpeggiator_events(&notes, &default_config(ArpMode::Converge, 5))?;
    assert_eq!(extract_notes(&converge), vec![60, 74, 64, 71, 67]);

    let diverge = render_arpeggiator_events(&notes, &default_config(ArpMode::Diverge, 5))?;
    assert_eq!(extract_notes(&diverge), vec![67, 71, 64, 74, 60]);
    Ok(())
}

#[test]
fn random_mode_is_bit_exact_deterministic() -> Result<(), ArpError> {
    let notes = c_major_triad();
    let cfg = default_config(ArpMode::Random, 32);
    let run_a = render_arpeggiator_events(&notes, &cfg)?;
    let run_b = render_arpeggiator_events(&notes, &cfg)?;
    assert_eq!(run_a, run_b);

    let mut different_seed = cfg;
    different_seed.seed = cfg.seed ^ 0xFFFF;
    let run_c = render_arpeggiator_events(&notes, &different_seed)?;
    assert_ne!(extract_notes(&run_a), extract_notes(&run_c));
    Ok(())
}

#[test]
fn octave_span_expands_and_clips_above_127() -> Result<(), ArpError> {
    let notes = vec![
        ArpInputNote {
            note: 112,
            velocity: 90,
        },
        ArpInputNote {
            note: 120,
            velocity: 90,
        },
    ];
    let mut cfg = default_config(ArpMode::Up, 4);
    cfg.octaves = 3;
    let events = render_arpeggiator_events(&notes, &cfg)?;
    assert_eq!(extract_notes(&events), vec![112, 120, 124, 112]);
    Ok(())
}

#[test]
fn gate_ratio_and_ratchet_preserve_exact_step_grid() -> Result<(), ArpError> {
    let notes = vec![ArpInputNote {
        note: 60,
        velocity: 100,
    }];
    let mut cfg = default_config(ArpMode::Up, 2);
    cfg.rate = ArpRate::Quarter;
    cfg.gate_ratio_permille = 750;
    cfg.ratchet_count = 3;
    cfg.ratchet_velocity_decay_permille = 800;
    cfg.start_tick = 480;

    let events = render_arpeggiator_events(&notes, &cfg)?;
    assert_eq!(events.len(), 6);

    assert_eq!(events[0].start_tick, 480);
    assert_eq!(events[0].duration_ticks, 240);
    assert_eq!(events[0].velocity, 100);

    assert_eq!(events[1].start_tick, 800);
    assert_eq!(events[1].duration_ticks, 240);
    assert_eq!(events[1].velocity, 80);

    assert_eq!(events[2].start_tick, 1120);
    assert_eq!(events[2].duration_ticks, 240);
    assert_eq!(events[2].velocity, 64);

    assert_eq!(events[3].start_tick, 1440);
    assert_eq!(events[5].start_tick, 2080);
    Ok(())
}

#[test]
fn swing_delays_odd_steps_and_preserves_pair_duration() -> Result<(), ArpError> {
    let notes = c_major_triad();
    let mut cfg = default_config(ArpMode::Up, 4);
    cfg.rate = ArpRate::Eighth;
    cfg.swing_permille = 600;
    cfg.gate_ratio_permille = 1000;

    let events = render_arpeggiator_events(&notes, &cfg)?;
    assert_eq!(events[0].start_tick, 0);
    assert_eq!(events[0].duration_ticks, 576);
    assert_eq!(events[1].start_tick, 576);
    assert_eq!(events[1].duration_ticks, 384);
    assert_eq!(events[2].start_tick, 960);
    assert_eq!(events[2].duration_ticks, 576);
    assert_eq!(events[3].start_tick, 1536);
    assert_eq!(events[3].duration_ticks, 384);
    Ok(())
}

#[test]
fn validation_rejects_boundary_violations_with_chinese_messages() {
    let valid_notes = c_major_triad();
    let valid_cfg = default_config(ArpMode::Up, 4);

    let err_empty = render_arpeggiator_events(&[], &valid_cfg);
    assert_eq!(err_empty, Err(ArpError::EmptyInputNotes));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let mut bad_note = valid_notes.clone();
    bad_note[0].note = 128;
    let err_note = render_arpeggiator_events(&bad_note, &valid_cfg);
    assert_eq!(err_note, Err(ArpError::InvalidMidiNote { note: 128 }));
    if let Err(err) = err_note {
        assert!(err.to_string().contains("音高"));
    }

    let mut bad_vel = valid_notes.clone();
    bad_vel[0].velocity = 0;
    let err_vel = render_arpeggiator_events(&bad_vel, &valid_cfg);
    assert_eq!(err_vel, Err(ArpError::InvalidVelocity { velocity: 0 }));

    let mut bad_oct = valid_cfg;
    bad_oct.octaves = 5;
    assert_eq!(
        render_arpeggiator_events(&valid_notes, &bad_oct),
        Err(ArpError::InvalidOctaves { octaves: 5 })
    );

    let mut bad_gate = valid_cfg;
    bad_gate.gate_ratio_permille = 0;
    assert_eq!(
        render_arpeggiator_events(&valid_notes, &bad_gate),
        Err(ArpError::InvalidGateRatio { permille: 0 })
    );

    let mut bad_ratchet = valid_cfg;
    bad_ratchet.ratchet_count = 9;
    assert_eq!(
        render_arpeggiator_events(&valid_notes, &bad_ratchet),
        Err(ArpError::InvalidRatchetCount { count: 9 })
    );

    let mut bad_swing = valid_cfg;
    bad_swing.swing_permille = 499;
    assert_eq!(
        render_arpeggiator_events(&valid_notes, &bad_swing),
        Err(ArpError::InvalidSwingRatio { permille: 499 })
    );

    let mut bad_steps = valid_cfg;
    bad_steps.total_steps = 0;
    assert_eq!(
        render_arpeggiator_events(&valid_notes, &bad_steps),
        Err(ArpError::InvalidTotalSteps {
            steps: 0,
            max: MAX_TOTAL_STEPS
        })
    );

    let mut overflow_cfg = valid_cfg;
    overflow_cfg.start_tick = u64::MAX - 10;
    assert!(matches!(
        render_arpeggiator_events(&valid_notes, &overflow_cfg),
        Err(ArpError::TickOverflow { .. })
    ));
}
