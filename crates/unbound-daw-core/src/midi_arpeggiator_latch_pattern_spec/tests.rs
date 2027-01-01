use super::*;

fn build_engine(config: ArpeggiatorConfig) -> ArpeggiatorLatchEngine {
    match ArpeggiatorLatchEngine::new(config) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化琶音器引擎失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.octave_span = 0;
    let err = ArpeggiatorLatchEngine::new(cfg.clone());
    assert_eq!(
        err.err(),
        Some(ArpeggiatorSpecError::InvalidOctaveSpan { octave_span: 0 })
    );
    if let Err(e) = ArpeggiatorLatchEngine::new(cfg) {
        assert!(e.to_string().contains("八度跨度"));
    }

    let mut cfg_gate = ArpeggiatorConfig::default();
    cfg_gate.gate_permille = 0;
    if let Err(e) = cfg_gate.validate() {
        assert_eq!(
            e,
            ArpeggiatorSpecError::InvalidGateLengthPermille { gate_permille: 0 }
        );
        assert!(e.to_string().contains("门限占空比"));
    } else {
        assert!(false, "零门限占空比应校验失败");
    }

    let mut cfg_gate_hi = ArpeggiatorConfig::default();
    cfg_gate_hi.gate_permille = 1001;
    assert_eq!(
        cfg_gate_hi.validate(),
        Err(ArpeggiatorSpecError::InvalidGateLengthPermille {
            gate_permille: 1001
        })
    );

    let mut cfg_ticks = ArpeggiatorConfig::default();
    cfg_ticks.step_ticks = 0;
    if let Err(e) = cfg_ticks.validate() {
        assert_eq!(e, ArpeggiatorSpecError::InvalidStepTicks { step_ticks: 0 });
        assert!(e.to_string().contains("步进时长"));
    } else {
        assert!(false, "零步进时长应校验失败");
    }

    let mut cfg_swing = ArpeggiatorConfig::default();
    cfg_swing.swing_permille = 499;
    assert_eq!(
        cfg_swing.validate(),
        Err(ArpeggiatorSpecError::InvalidSwingPermille {
            swing_permille: 499
        })
    );

    let mut cfg_transpose = ArpeggiatorConfig::default();
    cfg_transpose.transpose_semitones = 49;
    assert_eq!(
        cfg_transpose.validate(),
        Err(ArpeggiatorSpecError::InvalidTransposeSemitones { semitones: 49 })
    );

    let mut engine = build_engine(ArpeggiatorConfig::default());
    assert_eq!(
        engine.note_on(128, 100),
        Err(ArpeggiatorSpecError::InvalidMidiNote { note: 128 })
    );
    assert_eq!(
        engine.note_on(60, 0),
        Err(ArpeggiatorSpecError::InvalidVelocity { velocity: 0 })
    );
    assert_eq!(
        engine.note_on(60, 128),
        Err(ArpeggiatorSpecError::InvalidVelocity { velocity: 128 })
    );
    assert_eq!(
        engine.render_steps(0, 0),
        Err(ArpeggiatorSpecError::InvalidStepCount { step_count: 0 })
    );
}

#[test]
fn note_sort_orders_support_pitch_and_input_sequence() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.sort_order = NoteSortOrder::InputOrder;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(67, 90), Ok(()));
    assert_eq!(engine.note_on(60, 100), Ok(()));
    assert_eq!(engine.note_on(64, 95), Ok(()));

    let input_notes: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(input_notes, vec![67, 60, 64]);

    let mut rev_cfg = engine.config().clone();
    rev_cfg.sort_order = NoteSortOrder::InputOrderReverse;
    assert_eq!(engine.set_config(rev_cfg), Ok(()));
    let rev_notes: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(rev_notes, vec![64, 60, 67]);

    let mut asc_cfg = engine.config().clone();
    asc_cfg.sort_order = NoteSortOrder::PitchAscending;
    assert_eq!(engine.set_config(asc_cfg), Ok(()));
    let asc_notes: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(asc_notes, vec![60, 64, 67]);

    let mut desc_cfg = engine.config().clone();
    desc_cfg.sort_order = NoteSortOrder::PitchDescending;
    assert_eq!(engine.set_config(desc_cfg), Ok(()));
    let desc_notes: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(desc_notes, vec![67, 64, 60]);
}

#[test]
fn pattern_modes_generate_expected_step_sequences() {
    let cases = [
        (
            ArpPatternMode::Up,
            vec![vec![60], vec![64], vec![67], vec![72]],
        ),
        (
            ArpPatternMode::Down,
            vec![vec![72], vec![67], vec![64], vec![60]],
        ),
        (
            ArpPatternMode::UpDown,
            vec![vec![60], vec![64], vec![67], vec![72], vec![67], vec![64]],
        ),
        (
            ArpPatternMode::UpDownInclusive,
            vec![
                vec![60],
                vec![64],
                vec![67],
                vec![72],
                vec![72],
                vec![67],
                vec![64],
                vec![60],
            ],
        ),
        (
            ArpPatternMode::Converge,
            vec![vec![60], vec![72], vec![64], vec![67]],
        ),
        (
            ArpPatternMode::Diverge,
            vec![vec![67], vec![64], vec![72], vec![60]],
        ),
        (ArpPatternMode::Chord, vec![vec![60, 64, 67, 72]]),
    ];

    for (mode, expected) in cases {
        let mut cfg = ArpeggiatorConfig::default();
        cfg.pattern_mode = mode;
        let mut engine = build_engine(cfg);
        assert_eq!(engine.note_on(60, 100), Ok(()));
        assert_eq!(engine.note_on(64, 100), Ok(()));
        assert_eq!(engine.note_on(67, 100), Ok(()));
        assert_eq!(engine.note_on(72, 100), Ok(()));

        let actual: Vec<Vec<u8>> = engine
            .pattern_sequence()
            .into_iter()
            .map(|slot| slot.into_iter().map(|item| item.note).collect())
            .collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn octave_span_and_transpose_filter_out_of_range_midi_notes() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.octave_span = 3;
    cfg.octave_order = OctaveOrder::Ascending;
    cfg.transpose_semitones = 2;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(110, 100), Ok(()));
    assert_eq!(engine.note_on(114, 96), Ok(()));

    let pool = engine.expanded_pitch_pool();
    let notes_and_octaves: Vec<(u8, i8)> = pool.iter().map(|n| (n.note, n.octave_offset)).collect();
    assert_eq!(notes_and_octaves, vec![(112, 0), (116, 0), (124, 1)]);

    let mut desc_cfg = ArpeggiatorConfig::default();
    desc_cfg.octave_span = 3;
    desc_cfg.octave_order = OctaveOrder::Descending;
    desc_cfg.transpose_semitones = 0;
    let mut desc_engine = build_engine(desc_cfg);
    assert_eq!(desc_engine.note_on(14, 90), Ok(()));

    let desc_pool: Vec<(u8, i8)> = desc_engine
        .expanded_pitch_pool()
        .iter()
        .map(|n| (n.note, n.octave_offset))
        .collect();
    assert_eq!(desc_pool, vec![(14, 0), (2, -1)]);
}

#[test]
fn gate_length_and_swing_produce_exact_deterministic_ticks() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.step_ticks = 240;
    cfg.gate_permille = 500;
    cfg.swing_permille = 600;
    cfg.pattern_mode = ArpPatternMode::Up;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(60, 110), Ok(()));
    assert_eq!(engine.note_on(67, 100), Ok(()));

    let batches = match engine.render_steps(1000, 4) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "渲染步进失败：{}", err);
            return;
        }
    };

    assert_eq!(batches.len(), 4);

    assert_eq!(batches[0].start_tick, 1000);
    assert_eq!(batches[0].step_duration_ticks, 288);
    assert_eq!(batches[0].events.len(), 1);
    assert_eq!(batches[0].events[0].note, 60);
    assert_eq!(batches[0].events[0].duration_ticks, 144);
    assert_eq!(batches[0].events[0].end_tick, 1144);

    assert_eq!(batches[1].start_tick, 1288);
    assert_eq!(batches[1].step_duration_ticks, 192);
    assert_eq!(batches[1].events[0].note, 67);
    assert_eq!(batches[1].events[0].duration_ticks, 96);
    assert_eq!(batches[1].events[0].end_tick, 1384);

    assert_eq!(batches[2].start_tick, 1480);
    assert_eq!(batches[2].step_duration_ticks, 288);
    assert_eq!(batches[2].events[0].note, 60);
    assert_eq!(batches[2].events[0].duration_ticks, 144);

    assert_eq!(batches[3].start_tick, 1768);
    assert_eq!(batches[3].step_duration_ticks, 192);
    assert_eq!(batches[3].events[0].note, 67);
    assert_eq!(batches[3].events[0].duration_ticks, 96);
}

#[test]
fn latch_replace_on_new_chord_state_machine_transitions_correctly() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.latch_mode = LatchMode::ReplaceOnNewChord;
    cfg.retrigger_on_new_chord = true;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(60, 100), Ok(()));
    assert_eq!(engine.note_on(64, 100), Ok(()));
    assert_eq!(engine.note_on(67, 100), Ok(()));
    let _ = engine.next_step_at(0);
    let _ = engine.next_step_at(240);
    assert_eq!(engine.step_cursor(), 2);

    assert_eq!(engine.note_off(60), Ok(true));
    assert_eq!(engine.note_off(64), Ok(true));
    assert!(!engine.snapshot().awaiting_new_chord_replace);

    assert_eq!(engine.note_off(67), Ok(true));
    let snap_after_release = engine.snapshot();
    assert!(snap_after_release.physical_notes.is_empty());
    assert!(snap_after_release.awaiting_new_chord_replace);
    assert_eq!(
        snap_after_release
            .active_notes
            .iter()
            .map(|n| n.note)
            .collect::<Vec<u8>>(),
        vec![60, 64, 67]
    );

    let latched_step = engine.next_step_at(480);
    assert_eq!(latched_step.events[0].note, 67);

    assert_eq!(engine.note_on(62, 108), Ok(()));
    assert_eq!(engine.step_cursor(), 0);
    assert!(!engine.snapshot().awaiting_new_chord_replace);

    assert_eq!(engine.note_on(66, 105), Ok(()));
    let new_chord_notes: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(new_chord_notes, vec![62, 66]);

    let first_of_new = engine.next_step_at(720);
    assert_eq!(first_of_new.events[0].note, 62);
    assert_eq!(first_of_new.events[0].velocity, 108);
}

#[test]
fn latch_append_mode_accumulates_notes_and_preserves_input_order() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.latch_mode = LatchMode::Append;
    cfg.sort_order = NoteSortOrder::InputOrder;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(64, 90), Ok(()));
    assert_eq!(engine.note_off(64), Ok(true));
    assert_eq!(engine.note_on(60, 100), Ok(()));
    assert_eq!(engine.note_off(60), Ok(true));
    assert_eq!(engine.note_on(67, 110), Ok(()));
    assert_eq!(engine.note_off(67), Ok(true));

    assert_eq!(engine.note_on(64, 120), Ok(()));
    assert_eq!(engine.note_off(64), Ok(true));

    let notes: Vec<(u8, u8)> = engine
        .ordered_base_notes()
        .iter()
        .map(|n| (n.note, n.velocity))
        .collect();
    assert_eq!(notes, vec![(64, 120), (60, 100), (67, 110)]);
    assert!(!engine.snapshot().awaiting_new_chord_replace);

    assert_eq!(engine.toggle_latched_note(60, 100), Ok(false));
    let after_toggle: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(after_toggle, vec![64, 67]);

    assert_eq!(engine.toggle_latched_note(72, 105), Ok(true));
    let after_add: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(after_add, vec![64, 67, 72]);

    engine.clear_latch();
    assert!(engine.ordered_base_notes().is_empty());
    assert_eq!(engine.step_cursor(), 0);
}

#[test]
fn latch_off_and_mode_switching_keep_state_consistent() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.latch_mode = LatchMode::ReplaceOnNewChord;
    let mut engine = build_engine(cfg);

    assert_eq!(engine.note_on(60, 100), Ok(()));
    assert_eq!(engine.note_on(64, 100), Ok(()));
    assert_eq!(engine.note_off(60), Ok(true));

    let mut off_cfg = engine.config().clone();
    off_cfg.latch_mode = LatchMode::Off;
    assert_eq!(engine.set_config(off_cfg), Ok(()));

    let active_after_off: Vec<u8> = engine.ordered_base_notes().iter().map(|n| n.note).collect();
    assert_eq!(active_after_off, vec![64]);

    assert_eq!(engine.note_off(64), Ok(true));
    assert!(engine.ordered_base_notes().is_empty());
    let empty_batch = engine.next_step_at(0);
    assert!(empty_batch.events.is_empty());
}

#[test]
fn chord_unison_and_deterministic_flatten_events_match_across_runs() {
    let mut cfg = ArpeggiatorConfig::default();
    cfg.pattern_mode = ArpPatternMode::Chord;
    cfg.octave_span = 2;
    cfg.gate_permille = 750;
    cfg.step_ticks = 480;

    let mut engine_a = build_engine(cfg.clone());
    let mut engine_b = build_engine(cfg);

    for note in [60u8, 64, 67] {
        assert_eq!(engine_a.note_on(note, 100), Ok(()));
        assert_eq!(engine_b.note_on(note, 100), Ok(()));
    }

    let batches_a = match engine_a.render_steps(0, 2) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "渲染 A 失败：{}", err);
            return;
        }
    };
    let batches_b = match engine_b.render_steps(0, 2) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "渲染 B 失败：{}", err);
            return;
        }
    };

    assert_eq!(batches_a, batches_b);
    assert_eq!(batches_a[0].events.len(), 6);
    assert!(batches_a[0].events.iter().all(|e| e.is_chord_unison));
    assert!(batches_a[0].events.iter().all(|e| e.duration_ticks == 360));

    let flat_a = ArpeggiatorLatchEngine::flatten_events(&batches_a);
    let flat_b = ArpeggiatorLatchEngine::flatten_events(&batches_b);
    assert_eq!(flat_a, flat_b);
    assert_eq!(flat_a.len(), 12);
    assert_eq!(
        flat_a.iter().take(6).map(|e| e.note).collect::<Vec<u8>>(),
        vec![60, 64, 67, 72, 76, 79]
    );
}
