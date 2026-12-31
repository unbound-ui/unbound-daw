use super::{
    ArpDirection, ArpEngineSpec, ArpInputNote, ArpPatternConfig, ArpRateDivision, ArpStepLock,
    ArpeggiatorSpecError, StepLockMode,
};

fn triad_c_major() -> Vec<ArpInputNote> {
    vec![
        ArpInputNote {
            pitch: 64,
            velocity: 90,
        },
        ArpInputNote {
            pitch: 60,
            velocity: 100,
        },
        ArpInputNote {
            pitch: 67,
            velocity: 85,
        },
    ]
}

#[test]
fn ppq_and_rate_divisions_align_with_960() {
    assert_eq!(ArpEngineSpec::ppq(), 960);
    assert_eq!(ArpRateDivision::Quarter.ticks_at_ppq960(), 960);
    assert_eq!(ArpRateDivision::Eighth.ticks_at_ppq960(), 480);
    assert_eq!(ArpRateDivision::EighthTriplet.ticks_at_ppq960(), 320);
    assert_eq!(ArpRateDivision::Sixteenth.ticks_at_ppq960(), 240);
    assert_eq!(ArpRateDivision::SixteenthTriplet.ticks_at_ppq960(), 160);
    assert_eq!(ArpRateDivision::ThirtySecond.ticks_at_ppq960(), 120);
}

#[test]
fn labels_are_simplified_chinese() {
    assert_eq!(ArpDirection::Up.label_zh(), "上行");
    assert_eq!(ArpDirection::Down.label_zh(), "下行");
    assert_eq!(ArpDirection::UpDownInclusive.label_zh(), "往返（含端点）");
    assert_eq!(ArpDirection::UpDownExclusive.label_zh(), "往返（不含端点）");
    assert_eq!(ArpDirection::Random.label_zh(), "随机");
    assert_eq!(ArpDirection::Chord.label_zh(), "和弦");
    assert_eq!(ArpRateDivision::Sixteenth.label_zh(), "十六分音符");
}

#[test]
fn default_up_direction_sorts_and_repeats() -> Result<(), ArpeggiatorSpecError> {
    let mut cfg = ArpPatternConfig::default_sixteenth_up();
    cfg.step_count = 6;
    let engine = ArpEngineSpec::new(cfg)?;
    let plan = engine.render_cycle(&triad_c_major(), 0)?;
    let pitches: Vec<u8> = plan.events.iter().map(|e| e.pitch).collect();
    assert_eq!(pitches, vec![60, 64, 67, 60, 64, 67]);
    assert_eq!(plan.cycle_length_ticks, 1440);
    assert_eq!(plan.active_step_count, 6);
    assert_eq!(plan.skipped_step_count, 0);
    assert_eq!(plan.events[0].duration_ticks, 192);
    Ok(())
}

#[test]
fn down_and_updown_modes_follow_spec() -> Result<(), ArpeggiatorSpecError> {
    let mut down_cfg = ArpPatternConfig::default_sixteenth_up();
    down_cfg.direction = ArpDirection::Down;
    down_cfg.step_count = 6;
    let down_plan = ArpEngineSpec::new(down_cfg)?.render_cycle(&triad_c_major(), 0)?;
    assert_eq!(
        down_plan.events.iter().map(|e| e.pitch).collect::<Vec<_>>(),
        vec![67, 64, 60, 67, 64, 60]
    );

    let mut inc_cfg = ArpPatternConfig::default_sixteenth_up();
    inc_cfg.direction = ArpDirection::UpDownInclusive;
    inc_cfg.step_count = 6;
    let inc_plan = ArpEngineSpec::new(inc_cfg)?.render_cycle(&triad_c_major(), 0)?;
    assert_eq!(
        inc_plan.events.iter().map(|e| e.pitch).collect::<Vec<_>>(),
        vec![60, 64, 67, 67, 64, 60]
    );

    let mut exc_cfg = ArpPatternConfig::default_sixteenth_up();
    exc_cfg.direction = ArpDirection::UpDownExclusive;
    exc_cfg.step_count = 6;
    let exc_plan = ArpEngineSpec::new(exc_cfg)?.render_cycle(&triad_c_major(), 0)?;
    assert_eq!(
        exc_plan.events.iter().map(|e| e.pitch).collect::<Vec<_>>(),
        vec![60, 64, 67, 64, 60, 64]
    );
    Ok(())
}

#[test]
fn random_direction_is_deterministic_by_seed() -> Result<(), ArpeggiatorSpecError> {
    let mut cfg = ArpPatternConfig::default_sixteenth_up();
    cfg.direction = ArpDirection::Random;
    cfg.step_count = 12;
    cfg.seed = 42;
    let engine = ArpEngineSpec::new(cfg.clone())?;
    let a = engine.render_cycle(&triad_c_major(), 0)?;
    let b = engine.render_cycle(&triad_c_major(), 0)?;
    assert_eq!(a, b);

    cfg.seed = 99;
    let c = ArpEngineSpec::new(cfg)?.render_cycle(&triad_c_major(), 0)?;
    assert_ne!(a.events, c.events);
    Ok(())
}

#[test]
fn chord_direction_and_octave_span_work() -> Result<(), ArpeggiatorSpecError> {
    let mut cfg = ArpPatternConfig::default_sixteenth_up();
    cfg.direction = ArpDirection::Chord;
    cfg.octave_span = 2;
    cfg.step_count = 2;
    let plan = ArpEngineSpec::new(cfg)?.render_cycle(&triad_c_major(), 0)?;
    assert_eq!(plan.chord_step_count, 2);
    assert_eq!(plan.events.len(), 12);
    let step0: Vec<u8> = plan
        .events
        .iter()
        .filter(|e| e.step_index == 0)
        .map(|e| e.pitch)
        .collect();
    assert_eq!(step0, vec![60, 64, 67, 72, 76, 79]);
    Ok(())
}

#[test]
fn step_locks_support_rest_tie_accent_shift_ratchet_and_probability()
-> Result<(), ArpeggiatorSpecError> {
    let mut engine = ArpEngineSpec::default_sixteenth_up();
    let mut tie_lock = ArpStepLock::normal(1);
    tie_lock.mode = StepLockMode::Tie;
    engine.set_step_lock(tie_lock)?;

    let mut rest_lock = ArpStepLock::normal(2);
    rest_lock.mode = StepLockMode::Rest;
    engine.set_step_lock(rest_lock)?;

    let mut accent_lock = ArpStepLock::normal(3);
    accent_lock.mode = StepLockMode::Accent { velocity: 125 };
    accent_lock.semitone_shift = 12;
    accent_lock.gate_percent = Some(50);
    accent_lock.ratchet = 2;
    engine.set_step_lock(accent_lock)?;

    let mut mute_prob = ArpStepLock::normal(4);
    mute_prob.probability_percent = 0;
    engine.set_step_lock(mute_prob)?;

    let plan = engine.render_cycle(&triad_c_major(), 0)?;
    let first = &plan.events[0];
    assert_eq!(first.step_index, 0);
    assert!(first.tied);
    assert_eq!(first.duration_ticks, 480);

    let step3: Vec<_> = plan.events.iter().filter(|e| e.step_index == 3).collect();
    assert_eq!(step3.len(), 2);
    assert_eq!(step3[0].pitch, 72);
    assert_eq!(step3[0].velocity, 125);
    assert_eq!(step3[0].duration_ticks, 60);
    assert_eq!(step3[1].start_tick, step3[0].start_tick + 120);

    assert!(
        plan.events
            .iter()
            .all(|e| e.step_index != 2 && e.step_index != 4)
    );
    engine.clear_step_lock(2)?;
    assert!(!engine.config().step_locks.contains_key(&2));
    Ok(())
}

#[test]
fn swing_shifts_odd_steps_and_range_truncates_cleanly() -> Result<(), ArpeggiatorSpecError> {
    let mut cfg = ArpPatternConfig::default_sixteenth_up();
    cfg.step_count = 4;
    cfg.swing_percent = 60;
    let engine = ArpEngineSpec::new(cfg)?;
    let plan = engine.render_range(&triad_c_major(), 0, 600)?;
    assert_eq!(plan.events[0].start_tick, 0);
    assert_eq!(plan.events[1].start_tick, 288);
    assert_eq!(plan.events[2].start_tick, 480);
    assert_eq!(plan.events[2].duration_ticks, 120);
    Ok(())
}

#[test]
fn invalid_inputs_return_simplified_chinese_errors() {
    let empty_err = ArpEngineSpec::default_sixteenth_up().render_cycle(&[], 0);
    assert!(matches!(
        empty_err,
        Err(ArpeggiatorSpecError::EmptyInputNotes)
    ));
    if let Err(err) = empty_err {
        assert_eq!(err.to_string(), "输入音符列表不能为空");
    }

    assert!(matches!(
        ArpInputNote::new(128, 100),
        Err(ArpeggiatorSpecError::InvalidMidiNote { note: 128 })
    ));
    assert!(matches!(
        ArpInputNote::new(60, 0),
        Err(ArpeggiatorSpecError::InvalidVelocity { velocity: 0 })
    ));

    let mut bad_cfg = ArpPatternConfig::default_sixteenth_up();
    bad_cfg.octave_span = 5;
    assert!(matches!(
        ArpEngineSpec::new(bad_cfg),
        Err(ArpeggiatorSpecError::InvalidOctaveSpan { span: 5 })
    ));

    let mut bad_range_engine = ArpEngineSpec::default_sixteenth_up();
    assert!(matches!(
        bad_range_engine.render_range(&triad_c_major(), 100, 100),
        Err(ArpeggiatorSpecError::InvalidTickRange {
            start_tick: 100,
            end_tick: 100
        })
    ));

    let mut bad_lock = ArpStepLock::normal(0);
    bad_lock.ratchet = 9;
    assert!(matches!(
        bad_range_engine.set_step_lock(bad_lock),
        Err(ArpeggiatorSpecError::InvalidRatchetCount { count: 9 })
    ));

    let mut bad_gate = ArpStepLock::normal(0);
    bad_gate.gate_percent = Some(401);
    assert!(matches!(
        bad_range_engine.set_step_lock(bad_gate),
        Err(ArpeggiatorSpecError::InvalidGatePercent { gate_percent: 401 })
    ));

    let mut bad_shift = ArpStepLock::normal(0);
    bad_shift.semitone_shift = 25;
    assert!(matches!(
        bad_range_engine.set_step_lock(bad_shift),
        Err(ArpeggiatorSpecError::InvalidSemitoneShift { shift: 25 })
    ));

    let mut bad_prob = ArpStepLock::normal(0);
    bad_prob.probability_percent = 101;
    assert!(matches!(
        bad_range_engine.set_step_lock(bad_prob),
        Err(ArpeggiatorSpecError::InvalidProbability { percent: 101 })
    ));
}
