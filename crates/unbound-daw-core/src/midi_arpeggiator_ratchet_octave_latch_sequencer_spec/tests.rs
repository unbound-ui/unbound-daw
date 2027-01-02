use super::{
    ArpConfig, ArpDirection, ArpEngine, ArpEventKind, ArpSpecError, LatchMode, OctaveMode,
    RatchetCurve, StepOverride, VoiceRetriggerPolicy,
};

fn make_engine(config: ArpConfig) -> Result<ArpEngine, ArpSpecError> {
    ArpEngine::new(config)
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 0;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidStepTicks)
    );

    let mut cfg = ArpConfig::default();
    cfg.octave_span = 0;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidOctaveSpan(0))
    );

    let mut cfg = ArpConfig::default();
    cfg.octave_span = 6;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidOctaveSpan(6))
    );

    let mut cfg = ArpConfig::default();
    cfg.default_ratchet_count = 0;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidRatchetCount(0))
    );

    let mut cfg = ArpConfig::default();
    cfg.default_ratchet_count = 17;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidRatchetCount(17))
    );

    let mut cfg = ArpConfig::default();
    cfg.default_gate_ratio = 0.0;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidGateRatio)
    );

    let mut cfg = ArpConfig::default();
    cfg.default_gate_ratio = 1.2;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidGateRatio)
    );

    let mut cfg = ArpConfig::default();
    cfg.swing_ratio = 0.9;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidSwingRatio)
    );

    let mut cfg = ArpConfig::default();
    cfg.velocity_floor = 100;
    cfg.velocity_ceiling = 50;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::InvalidVelocityBounds)
    );

    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 2;
    cfg.default_ratchet_count = 4;
    assert_eq!(
        ArpEngine::new(cfg).err(),
        Some(ArpSpecError::StepTicksTooShortForRatchet {
            step_ticks: 2,
            ratchet_count: 4,
        })
    );
}

#[test]
fn note_input_validation_returns_chinese_errors() {
    let mut engine = match make_engine(ArpConfig::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let err_note = engine.note_on(128, 100, 0, 0).err();
    assert_eq!(err_note, Some(ArpSpecError::InvalidNoteNumber(128)));
    assert!(err_note.is_some_and(|e| e.to_string().contains("音符号")));

    let err_vel = engine.note_on(60, 0, 0, 0).err();
    assert_eq!(err_vel, Some(ArpSpecError::InvalidVelocity(0)));
    assert!(err_vel.is_some_and(|e| e.to_string().contains("力度")));

    let err_ch = engine.note_on(60, 100, 16, 0).err();
    assert_eq!(err_ch, Some(ArpSpecError::InvalidChannel(16)));
    assert!(err_ch.is_some_and(|e| e.to_string().contains("通道")));
}

#[test]
fn directional_ordering_modes_match_spec() -> Result<(), ArpSpecError> {
    let cases = [
        (ArpDirection::Up, vec![60u8, 64, 67]),
        (ArpDirection::Down, vec![67, 64, 60]),
        (ArpDirection::UpDownInclusive, vec![60, 64, 67, 67, 64, 60]),
        (ArpDirection::UpDownExclusive, vec![60, 64, 67, 64]),
        (ArpDirection::DownUpInclusive, vec![67, 64, 60, 60, 64, 67]),
        (ArpDirection::DownUpExclusive, vec![67, 64, 60, 64]),
        (ArpDirection::OrderPlayed, vec![67, 60, 64]),
        (ArpDirection::Converge, vec![60, 67, 64]),
        (ArpDirection::Diverge, vec![64, 60, 67]),
    ];

    for (dir, expected) in cases {
        let mut cfg = ArpConfig::default();
        cfg.direction = dir;
        let mut engine = make_engine(cfg)?;
        engine.note_on(67, 100, 0, 0)?;
        engine.note_on(60, 100, 0, 1)?;
        engine.note_on(64, 100, 0, 2)?;
        let notes: Vec<u8> = engine
            .expand_pattern()?
            .into_iter()
            .map(|n| n.note)
            .collect();
        assert_eq!(notes, expected);
    }
    Ok(())
}

#[test]
fn octave_span_sequential_and_interleaved_expand_correctly() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.octave_span = 3;
    cfg.octave_mode = OctaveMode::Sequential;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    engine.note_on(64, 100, 0, 0)?;
    let seq: Vec<u8> = engine
        .expand_pattern()?
        .into_iter()
        .map(|n| n.note)
        .collect();
    assert_eq!(seq, vec![60, 64, 72, 76, 84, 88]);

    let mut cfg = ArpConfig::default();
    cfg.octave_span = 3;
    cfg.octave_mode = OctaveMode::Interleaved;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    engine.note_on(64, 100, 0, 0)?;
    let inter: Vec<u8> = engine
        .expand_pattern()?
        .into_iter()
        .map(|n| n.note)
        .collect();
    assert_eq!(inter, vec![60, 72, 84, 64, 76, 88]);
    Ok(())
}

#[test]
fn octave_span_clips_notes_above_127() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.octave_span = 3;
    let mut engine = make_engine(cfg)?;
    engine.note_on(110, 90, 0, 0)?;
    let expanded = engine.expand_pattern()?;
    let notes: Vec<u8> = expanded.into_iter().map(|n| n.note).collect();
    assert_eq!(notes, vec![110, 122]);
    Ok(())
}

#[test]
fn ratchet_subdivision_and_velocity_curves() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 120;
    cfg.default_ratchet_count = 4;
    cfg.default_ratchet_curve = RatchetCurve::RampDown;
    cfg.ratchet_velocity_decay = 0.8;
    cfg.ratchet_gate_ratio = 0.5;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;

    let events = engine.step_once(0)?;
    let ons: Vec<(u64, u8, u8)> = events
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOn)
        .map(|ev| (ev.tick, ev.velocity, ev.ratchet_index))
        .collect();
    let offs: Vec<u64> = events
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOff)
        .map(|ev| ev.tick)
        .collect();

    assert_eq!(
        ons,
        vec![(0, 100, 0), (30, 80, 1), (60, 64, 2), (90, 51, 3)]
    );
    assert_eq!(offs, vec![15, 45, 75, 105]);

    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 120;
    cfg.default_ratchet_count = 3;
    cfg.default_ratchet_curve = RatchetCurve::RampUp;
    cfg.ratchet_velocity_decay = 0.5;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    let events = engine.step_once(0)?;
    let vels: Vec<u8> = events
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOn)
        .map(|ev| ev.velocity)
        .collect();
    assert_eq!(vels, vec![25, 50, 100]);

    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 100;
    cfg.default_ratchet_count = 3;
    cfg.default_ratchet_curve = RatchetCurve::AlternatingAccent;
    cfg.ratchet_velocity_decay = 0.6;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    let events = engine.step_once(0)?;
    let vels: Vec<u8> = events
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOn)
        .map(|ev| ev.velocity)
        .collect();
    assert_eq!(vels, vec![100, 60, 100]);
    Ok(())
}

#[test]
fn step_override_skip_accent_tie_and_ratchet() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 120;
    cfg.default_gate_ratio = 0.5;
    cfg.step_overrides.insert(
        0,
        StepOverride {
            skip: false,
            accent_delta: 20,
            gate_multiplier: 1.0,
            ratchet_count: Some(2),
            ratchet_curve: Some(RatchetCurve::Flat),
            tie_to_next: true,
        },
    );
    cfg.step_overrides.insert(
        1,
        StepOverride {
            skip: true,
            ..StepOverride::default()
        },
    );
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 80, 0, 0)?;
    engine.note_on(64, 80, 0, 0)?;

    let ev0 = engine.step_once(0)?;
    let on0: Vec<(u64, u8)> = ev0
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOn)
        .map(|ev| (ev.tick, ev.velocity))
        .collect();
    let off0: Vec<u64> = ev0
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOff)
        .map(|ev| ev.tick)
        .collect();
    assert_eq!(on0, vec![(0, 100), (60, 100)]);
    assert_eq!(off0, vec![48, 120]);

    let ev1 = engine.step_once(120)?;
    assert!(ev1.is_empty());
    Ok(())
}

#[test]
fn latch_hold_and_additive_and_clear_semantics() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.latch_mode = LatchMode::Hold;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    engine.note_on(64, 100, 0, 0)?;
    engine.note_off(60, 50)?;
    engine.note_off(64, 50)?;
    assert_eq!(engine.active_count(), 0);
    assert_eq!(engine.latched_count(), 2);

    engine.note_on(67, 100, 0, 100)?;
    assert_eq!(engine.latched_count(), 1);
    let notes: Vec<u8> = engine
        .expand_pattern()?
        .into_iter()
        .map(|n| n.note)
        .collect();
    assert_eq!(notes, vec![67]);

    let mut cfg = ArpConfig::default();
    cfg.latch_mode = LatchMode::Additive;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    engine.note_off(60, 10)?;
    engine.note_on(64, 100, 0, 20)?;
    engine.note_off(64, 30)?;
    assert_eq!(engine.latched_count(), 2);
    let _ = engine.step_once(0)?;
    let flushed = engine.clear_latch_at(240);
    assert_eq!(engine.latched_count(), 0);
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].kind, ArpEventKind::NoteOff);
    Ok(())
}

#[test]
fn swing_offsets_odd_steps_and_range_sorts_deterministically() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.step_ticks = 120;
    cfg.swing_ratio = 0.5;
    cfg.retrigger_policy = VoiceRetriggerPolicy::PreservePhase;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 100, 0, 0)?;
    engine.note_on(67, 100, 0, 0)?;

    let events = engine.step_range(0, 480)?;
    let on_ticks: Vec<u64> = events
        .iter()
        .filter(|ev| ev.kind == ArpEventKind::NoteOn)
        .map(|ev| ev.tick)
        .collect();
    assert_eq!(on_ticks, vec![0, 150, 240, 390]);
    assert_eq!(engine.cycle_count(), 2);
    let metrics = engine.render_summary_metrics(&events);
    assert_eq!(metrics.note_on_count, 4);
    assert_eq!(metrics.note_off_count, 4);
    assert_eq!(metrics.min_note, Some(60));
    assert_eq!(metrics.max_note, Some(67));
    Ok(())
}

#[test]
fn snapshot_and_restore_roundtrip_preserves_state() -> Result<(), ArpSpecError> {
    let mut cfg = ArpConfig::default();
    cfg.direction = ArpDirection::RandomDeterministic;
    cfg.seed = 42;
    let mut engine = make_engine(cfg)?;
    engine.note_on(60, 90, 0, 0)?;
    engine.note_on(64, 95, 0, 0)?;
    engine.note_on(67, 100, 0, 0)?;

    let _ = engine.step_once(0)?;
    let snap = engine.snapshot();
    let expected = engine.step_range(120, 480)?;

    engine.restore(snap);
    let actual = engine.step_range(120, 480)?;
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn invalid_time_range_returns_error() -> Result<(), ArpSpecError> {
    let mut engine = make_engine(ArpConfig::default())?;
    assert_eq!(
        engine.step_range(200, 100).err(),
        Some(ArpSpecError::InvalidTimeRange {
            start_tick: 200,
            end_tick: 100,
        })
    );
    Ok(())
}
