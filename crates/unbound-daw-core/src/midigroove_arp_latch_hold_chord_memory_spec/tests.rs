use super::*;

fn default_engine() -> ArpLatchEngine {
    let config = ArpLatchConfig::default();
    match ArpLatchEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(err.to_string().is_empty(), "初始化默认引擎失败：{err}");
            loop {}
        }
    }
}

fn load_cmaj7(engine: &mut ArpLatchEngine, start_tick: u64) {
    assert_eq!(engine.note_on(60, 100, start_tick), Ok(()));
    assert_eq!(engine.note_on(64, 96, start_tick + 10), Ok(()));
    assert_eq!(engine.note_on(67, 92, start_tick + 20), Ok(()));
    assert_eq!(engine.note_on(71, 88, start_tick + 30), Ok(()));
}

#[test]
fn validate_config_rejects_invalid_fields() {
    let mut cfg = ArpLatchConfig {
        ppq: 0,
        ..ArpLatchConfig::default()
    };
    assert_eq!(
        validate_config(&cfg),
        Err(ArpLatchSpecError::InvalidPpq { ppq: 0 })
    );

    cfg.ppq = 960;
    cfg.octave_span = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(ArpLatchSpecError::InvalidOctaveSpan {
            span: 0,
            max_span: 4
        })
    );

    cfg.octave_span = 5;
    assert_eq!(
        validate_config(&cfg),
        Err(ArpLatchSpecError::InvalidOctaveSpan {
            span: 5,
            max_span: 4
        })
    );

    cfg.octave_span = 1;
    cfg.step_ticks = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(ArpLatchSpecError::InvalidStepTicks { step_ticks: 0 })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = ArpLatchSpecError::InvalidNote { note: 200 };
    assert!(err.to_string().contains("音符号"));
    let err2 = ArpLatchSpecError::MemoryDisabled;
    assert!(err2.to_string().contains("和弦记忆"));
    let err3 = ArpLatchSpecError::EmptyChordSnapshot;
    assert!(err3.to_string().contains("空"));
}

#[test]
fn latch_toggle_replaces_previous_chord_on_fresh_press() {
    let mut engine = default_engine();
    load_cmaj7(&mut engine, 0);
    assert_eq!(engine.latched_count(), 4);
    assert_eq!(engine.note_off(60, 100), Ok(()));
    assert_eq!(engine.note_off(64, 100), Ok(()));
    assert_eq!(engine.note_off(67, 100), Ok(()));
    assert_eq!(engine.note_off(71, 100), Ok(()));
    assert_eq!(engine.physical_count(), 0);
    assert_eq!(engine.latched_count(), 4);

    assert_eq!(engine.note_on(62, 105, 480), Ok(()));
    assert_eq!(engine.latched_count(), 1);
    assert_eq!(engine.active_notes_set(), BTreeSet::from([62]));
}

#[test]
fn latch_accumulate_keeps_notes_across_releases() {
    let cfg = ArpLatchConfig {
        latch_mode: ArpLatchMode::LatchAccumulate,
        ..ArpLatchConfig::default()
    };
    let mut engine = ArpLatchEngine::new(cfg).ok();
    assert!(engine.is_some());
    if let Some(ref mut eng) = engine {
        assert_eq!(eng.note_on(60, 100, 0), Ok(()));
        assert_eq!(eng.note_off(60, 60), Ok(()));
        assert_eq!(eng.note_on(67, 95, 120), Ok(()));
        assert_eq!(eng.note_off(67, 180), Ok(()));
        assert_eq!(eng.active_notes_set(), BTreeSet::from([60, 67]));
        eng.clear_latch();
        assert_eq!(eng.latched_count(), 0);
    }
}

#[test]
fn hold_while_any_pressed_clears_when_last_key_released() {
    let cfg = ArpLatchConfig {
        latch_mode: ArpLatchMode::HoldWhileAnyPressed,
        ..ArpLatchConfig::default()
    };
    let mut engine = ArpLatchEngine::new(cfg).ok();
    assert!(engine.is_some());
    if let Some(ref mut eng) = engine {
        assert_eq!(eng.note_on(60, 100, 0), Ok(()));
        assert_eq!(eng.note_on(64, 100, 20), Ok(()));
        assert_eq!(eng.note_off(60, 100), Ok(()));
        assert_eq!(eng.latched_count(), 2);
        assert_eq!(eng.note_off(64, 200), Ok(()));
        assert_eq!(eng.latched_count(), 0);
    }
}

#[test]
fn all_trigger_orders_produce_expected_patterns() {
    let mut notes = BTreeMap::new();
    notes.insert(
        64,
        HeldNote {
            note: 64,
            velocity: 100,
            order_index: 0,
            pressed_tick: 0,
        },
    );
    notes.insert(
        60,
        HeldNote {
            note: 60,
            velocity: 100,
            order_index: 1,
            pressed_tick: 10,
        },
    );
    notes.insert(
        67,
        HeldNote {
            note: 67,
            velocity: 100,
            order_index: 2,
            pressed_tick: 20,
        },
    );

    let pick = |order: ArpTriggerOrder| -> Vec<u8> {
        build_ordered_sequence(&notes, order, 1, 42)
            .into_iter()
            .map(|n| n.note)
            .collect()
    };

    assert_eq!(pick(ArpTriggerOrder::AsPlayed), vec![64, 60, 67]);
    assert_eq!(pick(ArpTriggerOrder::Up), vec![60, 64, 67]);
    assert_eq!(pick(ArpTriggerOrder::Down), vec![67, 64, 60]);
    assert_eq!(
        pick(ArpTriggerOrder::UpDownInclusive),
        vec![60, 64, 67, 67, 64, 60]
    );
    assert_eq!(pick(ArpTriggerOrder::UpDownExclusive), vec![60, 64, 67, 64]);
    assert_eq!(pick(ArpTriggerOrder::Converge), vec![60, 67, 64]);
    assert_eq!(pick(ArpTriggerOrder::Diverge), vec![64, 67, 60]);
    assert_eq!(
        pick(ArpTriggerOrder::RandomSeeded),
        pick(ArpTriggerOrder::RandomSeeded)
    );
}

#[test]
fn order_switch_respects_next_beat_policy_and_records_audit() {
    let mut engine = default_engine();
    load_cmaj7(&mut engine, 0);

    let req = engine.request_order_switch(
        ArpTriggerOrder::Down,
        OrderSwitchPolicy::NextBeat,
        240,
        false,
    );
    assert!(req.is_ok());
    if let Ok(pending) = req {
        assert_eq!(pending.effective_tick, 960);
    }
    assert_eq!(engine.active_order(), ArpTriggerOrder::Up);

    let step1 = engine.advance_step(480);
    assert!(matches!(step1, Ok(Some(ev)) if !ev.switched_on_step && ev.note == 60));

    let step2 = engine.advance_step(960);
    assert!(matches!(
        step2,
        Ok(Some(ev)) if ev.switched_on_step && ev.active_order == ArpTriggerOrder::Down && ev.note == 71
    ));
    assert_eq!(engine.audit_history().len(), 1);
    assert_eq!(engine.audit_history()[0].from_order, ArpTriggerOrder::Up);
    assert_eq!(engine.audit_history()[0].to_order, ArpTriggerOrder::Down);
}

#[test]
fn chord_memory_bank_save_recall_and_retain_common_tones() {
    let mut engine = default_engine();
    load_cmaj7(&mut engine, 0);
    let saved = engine.save_chord_memory(1, String::from("Cmaj7"), 0);
    assert!(saved.is_ok());
    if let Ok(snap) = saved {
        assert_eq!(snap.root_pitch_class, 0);
        assert_eq!(snap.notes.len(), 4);
    }

    assert_eq!(engine.note_on(60, 100, 100), Ok(()));
    assert_eq!(engine.note_off(60, 110), Ok(()));
    assert_eq!(engine.note_off(64, 110), Ok(()));
    assert_eq!(engine.note_off(67, 110), Ok(()));
    assert_eq!(engine.note_off(71, 110), Ok(()));

    engine.clear_latch();
    assert_eq!(engine.note_on(60, 80, 200), Ok(()));
    assert_eq!(engine.note_on(65, 80, 210), Ok(()));
    assert_eq!(engine.recall_chord_memory(1, 240), Ok(()));
    assert_eq!(engine.active_notes_set(), BTreeSet::from([60, 64, 67, 71]));
}

#[test]
fn crossfade_cycle_defers_chord_recall_until_cycle_boundary() {
    let cfg = ArpLatchConfig {
        transition_policy: ChordTransitionPolicy::CrossfadeCycle,
        ..ArpLatchConfig::default()
    };
    let mut engine = ArpLatchEngine::new(cfg).ok();
    assert!(engine.is_some());
    if let Some(ref mut eng) = engine {
        assert_eq!(eng.note_on(60, 100, 0), Ok(()));
        assert_eq!(eng.note_on(64, 100, 10), Ok(()));
        assert!(eng.save_chord_memory(0, String::from("双音"), 20).is_ok());

        eng.clear_latch();
        assert_eq!(eng.note_on(67, 100, 30), Ok(()));
        assert_eq!(eng.note_on(71, 100, 40), Ok(()));

        let s0 = eng.advance_step(0);
        assert!(matches!(s0, Ok(Some(ev)) if ev.note == 67));
        assert_eq!(eng.recall_chord_memory(0, 240), Ok(()));

        let s1 = eng.advance_step(240);
        assert!(matches!(s1, Ok(Some(ev)) if ev.note == 71));

        let s2 = eng.advance_step(480);
        assert!(matches!(s2, Ok(Some(ev)) if ev.note == 60));
    }
}

#[test]
fn common_tone_partition_splits_sets_accurately() {
    let current = BTreeSet::from([60, 64, 67, 71]);
    let incoming = BTreeSet::from([60, 64, 69, 72]);
    let (retained, added, removed) = common_tone_partition(&current, &incoming);
    assert_eq!(retained, BTreeSet::from([60, 64]));
    assert_eq!(added, BTreeSet::from([69, 72]));
    assert_eq!(removed, BTreeSet::from([67, 71]));
}
