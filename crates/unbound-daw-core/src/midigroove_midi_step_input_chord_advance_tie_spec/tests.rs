use super::*;

#[test]
fn division_and_tuplet_ticks_match_ppq_960() {
    let ppq = default_ppq();
    assert_eq!(ppq, 960);
    assert_eq!(StepDivision::Quarter.base_ticks(ppq), Ok(960));
    assert_eq!(StepDivision::Eighth.base_ticks(ppq), Ok(480));
    assert_eq!(StepDivision::Sixteenth.base_ticks(ppq), Ok(240));
    assert_eq!(StepDivision::TripletEighth.base_ticks(ppq), Ok(320));
    assert_eq!(StepDivision::DottedQuarter.base_ticks(ppq), Ok(1440));
    assert_eq!(StepDivision::Quarter.code_name(), "quarter");
    assert_eq!(StepDivision::Quarter.label_zh(), "四分音符");

    let triplet = TupletModifier::triplet();
    assert_eq!(triplet.apply_to_ticks(480), Ok(320));
    let quintuplet = TupletModifier::quintuplet();
    assert_eq!(quintuplet.apply_to_ticks(960), Ok(768));
}

#[test]
fn chord_aggregation_commits_on_all_keys_released() {
    let config = StepInputConfig {
        division: StepDivision::Quarter,
        gate: GateMode::Normal,
        chord_advance: ChordAdvancePolicy::HybridReleaseOrTimeout,
        window_ms: 80,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 96,
                timestamp: 100,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 64,
                velocity: 100,
                timestamp: 112,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 67,
                velocity: 92,
                timestamp: 120,
            })
            .is_ok()
    );
    assert_eq!(engine.cursor_tick(), 0);
    assert_eq!(engine.notes().len(), 0);

    assert!(
        engine
            .apply_event(StepInputEvent::NoteOff {
                channel: 0,
                pitch: 60,
                timestamp: 160,
            })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 0);
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOff {
                channel: 0,
                pitch: 64,
                timestamp: 165,
            })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 0);
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOff {
                channel: 0,
                pitch: 67,
                timestamp: 170,
            })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 3);
    assert_eq!(engine.cursor_tick(), 960);
}

#[test]
fn window_timeout_flushes_chord_on_next_onset_and_heartbeat() {
    let config = StepInputConfig {
        division: StepDivision::Eighth,
        chord_advance: ChordAdvancePolicy::WindowTimeout,
        window_ms: 40,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 90,
                timestamp: 10,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 67,
                velocity: 95,
                timestamp: 70,
            })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 1);
    assert_eq!(engine.cursor_tick(), 480);

    assert!(
        engine
            .apply_event(StepInputEvent::TickHeartbeat { timestamp: 120 })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 2);
    assert_eq!(engine.cursor_tick(), 960);
}

#[test]
fn duplicate_pitch_policy_keeps_highest_velocity() {
    let config = StepInputConfig {
        chord_duplicate: ChordDuplicatePolicy::KeepHighestVelocity,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 70,
                timestamp: 0,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 112,
                timestamp: 10,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    assert_eq!(engine.notes().len(), 1);
    assert_eq!(
        engine.notes().values().next().map(|n| n.velocity),
        Some(112)
    );
    assert_eq!(engine.build_report().dropped_duplicates, 1);
}

#[test]
fn tie_extends_duration_and_rest_breaks_tie_chain() {
    let config = StepInputConfig {
        division: StepDivision::Quarter,
        gate: GateMode::Legato,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 62,
                velocity: 90,
                timestamp: 0,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    assert!(
        engine
            .apply_event(StepInputEvent::ApplyTie {
                mode: TieMode::TieAllActive,
            })
            .is_ok()
    );
    let first = engine.notes().values().next();
    assert_eq!(first.map(|n| n.duration_ticks), Some(1920));
    assert_eq!(first.map(|n| n.tie_segments), Some(2));
    assert_eq!(engine.cursor_tick(), 1920);

    assert!(engine.apply_event(StepInputEvent::AdvanceRest).is_ok());
    assert_eq!(engine.cursor_tick(), 2880);
    assert_eq!(
        engine.apply_event(StepInputEvent::ApplyTie {
            mode: TieMode::TieAllActive,
        }),
        Err(StepInputError::NoPreviousChordForTie)
    );
}

#[test]
fn undo_redo_and_backspace_preserve_state_integrity() {
    let config = StepInputConfig {
        division: StepDivision::Eighth,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 100,
                timestamp: 0,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    let fp_after_first = engine.fingerprint_fnv1a64();
    assert!(engine.apply_event(StepInputEvent::AdvanceRest).is_ok());
    assert_eq!(engine.cursor_tick(), 960);

    assert!(engine.apply_event(StepInputEvent::Undo).is_ok());
    assert_eq!(engine.cursor_tick(), 480);
    assert_eq!(engine.fingerprint_fnv1a64(), fp_after_first);

    assert!(engine.apply_event(StepInputEvent::Redo).is_ok());
    assert_eq!(engine.cursor_tick(), 960);

    assert!(engine.apply_event(StepInputEvent::Backspace).is_ok());
    assert_eq!(engine.cursor_tick(), 480);
}

#[test]
fn codec_round_trip_and_deterministic_simulation() {
    let config = StepInputConfig {
        division: StepDivision::Quarter,
        gate: GateMode::Legato,
        velocity_mode: VelocityMode::StepAccent {
            base: 80,
            downbeat_boost: 25,
        },
        ..StepInputConfig::default()
    };
    let script = vec![
        StepInputEvent::NoteOn {
            channel: 0,
            pitch: 60,
            velocity: 70,
            timestamp: 0,
        },
        StepInputEvent::NoteOn {
            channel: 0,
            pitch: 64,
            velocity: 70,
            timestamp: 5,
        },
        StepInputEvent::FlushChord,
        StepInputEvent::ApplyTie {
            mode: TieMode::TieLastChordForce,
        },
        StepInputEvent::AdvanceRest,
    ];
    let report_a = simulate_script(&config, &script);
    let report_b = simulate_script(&config, &script);
    assert_eq!(report_a, report_b);

    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    for ev in script {
        assert!(engine.apply_event(ev).is_ok());
    }
    let encoded = engine.encode_session_text();
    let decoded = match StepInputEngine::decode_session_text(&encoded) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解码失败：{err}");
            return;
        }
    };
    assert_eq!(decoded.fingerprint_fnv1a64(), engine.fingerprint_fnv1a64());
    assert_eq!(decoded.notes().len(), 2);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err = StepInputError::InvalidPpq { actual: 12 };
    assert!(err.to_string().contains("PPQ 基准值无效"));

    let mut bad = StepInputConfig::default();
    bad.max_polyphony = 0;
    let res = StepInputEngine::new(bad);
    assert_eq!(
        res.err(),
        Some(StepInputError::InvalidMaxPolyphony { limit: 0 })
    );
}

#[test]
fn overwrite_and_insert_shift_edit_modes() {
    let config = StepInputConfig {
        division: StepDivision::Quarter,
        gate: GateMode::Legato,
        edit_mode: StepEditMode::Append,
        ..StepInputConfig::default()
    };
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 90,
                timestamp: 0,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    assert!(
        engine
            .apply_event(StepInputEvent::SetCursorTick { tick: 0 })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::SetEditMode {
                mode: StepEditMode::InsertShift,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 67,
                velocity: 95,
                timestamp: 20,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    assert_eq!(engine.notes().len(), 2);
    let starts: BTreeSet<u64> = engine.notes().values().map(|n| n.start_tick).collect();
    assert!(starts.contains(&0));
    assert!(starts.contains(&960));

    assert!(
        engine
            .apply_event(StepInputEvent::SetCursorTick { tick: 0 })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::SetEditMode {
                mode: StepEditMode::Overwrite,
            })
            .is_ok()
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 72,
                velocity: 100,
                timestamp: 40,
            })
            .is_ok()
    );
    assert!(engine.apply_event(StepInputEvent::FlushChord).is_ok());
    let pitches: BTreeSet<u8> = engine.notes().values().map(|n| n.pitch).collect();
    assert!(!pitches.contains(&67));
    assert!(pitches.contains(&72));
}

#[test]
fn velocity_zero_treated_as_note_off_and_clock_monotonic() {
    let config = StepInputConfig::default();
    let mut engine = match StepInputEngine::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 90,
                timestamp: 100,
            })
            .is_ok()
    );
    assert_eq!(
        engine.apply_event(StepInputEvent::NoteOn {
            channel: 0,
            pitch: 64,
            velocity: 90,
            timestamp: 50,
        }),
        Err(StepInputError::MonotonicClockViolation {
            previous: 100,
            current: 50,
        })
    );
    assert!(
        engine
            .apply_event(StepInputEvent::NoteOn {
                channel: 0,
                pitch: 60,
                velocity: 0,
                timestamp: 110,
            })
            .is_ok()
    );
    assert_eq!(engine.notes().len(), 1);
}
