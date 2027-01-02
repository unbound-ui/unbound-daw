use super::{
    ArpConfig, ArpEngine, ArpOrderMode, ArpPatternStep, ArpRate, ArpSpecError, HeldNote,
    LatchEngine, LatchMode, OctaveOverflowPolicy, OctaveSpanMode, RetriggerMode,
    ScheduledEventKind, StepAccent, VelocityMode, apply_order_mode, build_octave_offsets,
    expand_notes_with_octaves, shift_pitch_with_policy, tick_to_sample_frame,
};

fn sample_triad() -> Vec<HeldNote> {
    vec![
        HeldNote {
            pitch: 64,
            velocity: 100,
            channel: 0,
            press_order: 2,
            press_tick: 10,
            note_id: 2,
        },
        HeldNote {
            pitch: 60,
            velocity: 96,
            channel: 0,
            press_order: 1,
            press_tick: 0,
            note_id: 1,
        },
        HeldNote {
            pitch: 67,
            velocity: 104,
            channel: 0,
            press_order: 3,
            press_tick: 20,
            note_id: 3,
        },
    ]
}

fn pitches(notes: &[HeldNote]) -> Vec<u8> {
    notes.iter().map(|n| n.pitch).collect()
}

#[test]
fn ppq_rates_and_sample_frame_conversion() -> Result<(), ArpSpecError> {
    assert_eq!(ArpRate::Whole.step_ticks(960)?, 3840);
    assert_eq!(ArpRate::Half.step_ticks(960)?, 1920);
    assert_eq!(ArpRate::Quarter.step_ticks(960)?, 960);
    assert_eq!(ArpRate::Eighth.step_ticks(960)?, 480);
    assert_eq!(ArpRate::EighthTriplet.step_ticks(960)?, 320);
    assert_eq!(ArpRate::Sixteenth.step_ticks(960)?, 240);
    assert_eq!(ArpRate::SixteenthTriplet.step_ticks(960)?, 160);
    assert_eq!(ArpRate::ThirtySecond.step_ticks(960)?, 120);
    assert_eq!(ArpRate::DottedEighth.step_ticks(960)?, 720);
    assert_eq!(
        ArpRate::Custom {
            numerator: 3,
            denominator: 5
        }
        .step_ticks(960)?,
        576
    );
    assert!(ArpRate::Quarter.step_ticks(480).is_err());
    let frames = tick_to_sample_frame(960, 120_000, 48_000)?;
    assert_eq!(frames, 24_000);
    assert!(tick_to_sample_frame(960, 10_000, 48_000).is_err());
    assert!(tick_to_sample_frame(960, 120_000, 0).is_err());
    Ok(())
}

#[test]
fn latch_standard_add_only_and_sustain_semantics() -> Result<(), ArpSpecError> {
    let mut latch = LatchEngine::new(LatchMode::Standard);
    assert!(latch.note_on(60, 100, 0, 0)?);
    assert!(!latch.note_on(64, 90, 0, 10)?);
    assert!(!latch.note_on(67, 80, 0, 20)?);
    latch.note_off(60, 100)?;
    latch.note_off(64, 110)?;
    latch.note_off(67, 120)?;
    assert!(latch.is_latched());
    assert_eq!(pitches(&latch.active_notes_sorted()), vec![60, 64, 67]);

    assert!(!latch.note_on(62, 110, 0, 200)?);
    assert_eq!(pitches(&latch.active_notes_sorted()), vec![62]);
    assert!(!latch.note_on(65, 110, 0, 210)?);
    assert_eq!(pitches(&latch.active_notes_sorted()), vec![62, 65]);

    latch.note_on(65, 0, 0, 220)?;
    assert_eq!(latch.physical_count(), 1);
    assert_eq!(latch.active_count(), 2);

    latch.set_mode(LatchMode::AddOnly);
    latch.note_off(62, 230)?;
    latch.note_on(69, 95, 0, 300)?;
    assert_eq!(pitches(&latch.active_notes_sorted()), vec![62, 65, 69]);
    latch.clear_latch();
    assert_eq!(latch.active_count(), 0);

    latch.set_mode(LatchMode::MomentaryRetrigger);
    latch.sustain_pedal(true);
    latch.note_on(60, 100, 0, 400)?;
    latch.note_off(60, 450)?;
    assert_eq!(latch.active_count(), 1);
    latch.sustain_pedal(false);
    assert_eq!(latch.active_count(), 0);
    Ok(())
}

#[test]
fn octave_span_modes_and_overflow_policies() -> Result<(), ArpSpecError> {
    assert_eq!(
        build_octave_offsets(3, 0, OctaveSpanMode::Up)?,
        vec![0, 1, 2]
    );
    assert_eq!(
        build_octave_offsets(3, 0, OctaveSpanMode::Down)?,
        vec![2, 1, 0]
    );
    assert_eq!(
        build_octave_offsets(3, 0, OctaveSpanMode::UpDownInclusive)?,
        vec![0, 1, 2, 2, 1, 0]
    );
    assert_eq!(
        build_octave_offsets(3, 0, OctaveSpanMode::UpDownExclusive)?,
        vec![0, 1, 2, 1]
    );
    assert_eq!(
        build_octave_offsets(4, 0, OctaveSpanMode::Alternating)?,
        vec![0, 3, 1, 2]
    );
    assert_eq!(
        build_octave_offsets(4, -1, OctaveSpanMode::MirrorOutward)?,
        vec![1, 2, 0, -1]
    );

    assert_eq!(
        shift_pitch_with_policy(120, 12, OctaveOverflowPolicy::Clamp),
        Some(127)
    );
    assert_eq!(
        shift_pitch_with_policy(120, 12, OctaveOverflowPolicy::Drop),
        None
    );
    assert_eq!(
        shift_pitch_with_policy(120, 12, OctaveOverflowPolicy::FoldDown),
        Some(120)
    );
    assert_eq!(
        shift_pitch_with_policy(4, -12, OctaveOverflowPolicy::FoldDown),
        Some(4)
    );
    Ok(())
}

#[test]
fn order_modes_and_determinism() -> Result<(), ArpSpecError> {
    let triad = sample_triad();
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::Up, 1, 0)?),
        vec![60, 64, 67]
    );
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::Down, 1, 0)?),
        vec![67, 64, 60]
    );
    assert_eq!(
        pitches(&apply_order_mode(
            &triad,
            &ArpOrderMode::UpDownInclusive,
            1,
            0
        )?),
        vec![60, 64, 67, 67, 64, 60]
    );
    assert_eq!(
        pitches(&apply_order_mode(
            &triad,
            &ArpOrderMode::UpDownExclusive,
            1,
            0
        )?),
        vec![60, 64, 67, 64]
    );
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::AsPlayed, 1, 0)?),
        vec![60, 64, 67]
    );
    assert_eq!(
        pitches(&apply_order_mode(
            &triad,
            &ArpOrderMode::AsPlayedReverse,
            1,
            0
        )?),
        vec![67, 64, 60]
    );
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::Converge, 1, 0)?),
        vec![60, 67, 64]
    );
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::PinkyUp, 1, 0)?),
        vec![60, 67, 64, 67]
    );
    assert_eq!(
        pitches(&apply_order_mode(&triad, &ArpOrderMode::ThumbUp, 1, 0)?),
        vec![60, 64, 60, 67]
    );
    assert_eq!(
        pitches(&apply_order_mode(
            &triad,
            &ArpOrderMode::CustomIndices(vec![2, 0, 1, 0]),
            1,
            0
        )?),
        vec![67, 60, 64, 60]
    );
    assert!(apply_order_mode(&triad, &ArpOrderMode::CustomIndices(vec![5]), 1, 0).is_err());

    let r1 = apply_order_mode(&triad, &ArpOrderMode::RandomDeterministic, 42, 7)?;
    let r2 = apply_order_mode(&triad, &ArpOrderMode::RandomDeterministic, 42, 7)?;
    assert_eq!(pitches(&r1), pitches(&r2));

    let mut cfg = ArpConfig::default();
    cfg.octave_span = 2;
    cfg.octave_span_mode = OctaveSpanMode::Up;
    cfg.order_mode = ArpOrderMode::Up;
    let expanded = expand_notes_with_octaves(&triad, &cfg, 0)?;
    let exp_pitches: Vec<u8> = expanded.iter().map(|s| s.pitch).collect();
    assert_eq!(exp_pitches, vec![60, 64, 67, 72, 76, 79]);
    Ok(())
}

#[test]
fn engine_swing_pattern_velocity_and_audit() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.rate = ArpRate::Sixteenth;
    cfg.latch_mode = LatchMode::Standard;
    cfg.octave_span = 2;
    cfg.gate_bps = 5000;
    cfg.swing_bps = 6000;
    cfg.velocity_mode = VelocityMode::RampUp {
        min_velocity: 60,
        max_velocity: 110,
    };
    cfg.pattern = vec![
        ArpPatternStep {
            active: true,
            accent: StepAccent::Accent,
            velocity_scale_bps: 10000,
            gate_override_bps: None,
            transpose_semitones: 0,
        },
        ArpPatternStep {
            active: true,
            accent: StepAccent::Normal,
            velocity_scale_bps: 10000,
            gate_override_bps: None,
            transpose_semitones: 0,
        },
        ArpPatternStep {
            active: true,
            accent: StepAccent::Rest,
            velocity_scale_bps: 10000,
            gate_override_bps: None,
            transpose_semitones: 0,
        },
        ArpPatternStep {
            active: true,
            accent: StepAccent::Tie,
            velocity_scale_bps: 10000,
            gate_override_bps: Some(15000),
            transpose_semitones: 12,
        },
    ];
    cfg.retrigger_mode = RetriggerMode::ResetOnFirstNote;

    let mut engine = ArpEngine::new(cfg)?;
    engine.note_on(60, 90, 0, 0)?;
    engine.note_on(64, 90, 0, 0)?;
    engine.note_off(60, 10)?;
    engine.note_off(64, 10)?;

    let events = engine.process_block(0, 960, 3840)?;
    let note_ons: Vec<_> = events
        .iter()
        .filter(|e| e.kind == ScheduledEventKind::NoteOn)
        .copied()
        .collect();
    assert_eq!(note_ons.len(), 3);
    assert_eq!(note_ons[0].tick, 0);
    assert_eq!(note_ons[1].tick, 288);
    assert!(note_ons[2].tied);
    assert_eq!(note_ons[2].pitch, 88);

    let report = engine.audit_invariants()?;
    assert!(report.consistent);
    assert_eq!(report.active_latched_notes, 2);

    let offs = engine.all_notes_off(960);
    assert!(!offs.is_empty() || report.sounding_notes == 0);
    let after = engine.audit_invariants()?;
    assert_eq!(after.sounding_notes, 0);
    Ok(())
}

#[test]
fn engine_errors_are_simplified_chinese() {
    let mut cfg = ArpConfig::default();
    cfg.ppq = 480;
    let err = cfg.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    let mut engine_cfg = ArpConfig::default();
    engine_cfg.octave_span = 9;
    let err2 = ArpEngine::new(engine_cfg).err();
    assert!(err2.is_some());
    if let Some(e) = err2 {
        let msg = e.to_string();
        assert!(msg.contains("八度跨度"));
    }
}
