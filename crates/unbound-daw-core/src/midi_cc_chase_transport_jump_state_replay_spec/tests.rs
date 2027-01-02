use super::*;

fn ev(id: u64, track: u32, ch: u8, tick: u64, seq: u32, kind: ChaseEventKind) -> ChaseEvent {
    ChaseEvent {
        id: EventId(id),
        track_id: TrackId(track),
        channel: ch,
        tick,
        seq,
        kind,
    }
}

fn empty_req(from_tick: u64, to_tick: u64) -> TransportJumpRequest {
    TransportJumpRequest {
        from_tick,
        to_tick,
        reason: JumpReason::Seek,
        active_loop: None,
        target_tracks: None,
        target_channels: None,
    }
}

#[test]
fn ppq_scaling_and_validation() {
    assert_eq!(scale_tick_to_ppq960(0, 480), Ok(0));
    assert_eq!(scale_tick_to_ppq960(480, 480), Ok(960));
    assert_eq!(scale_tick_to_ppq960(120, 240), Ok(480));
    assert_eq!(scale_tick_to_ppq960(960, 960), Ok(960));
    assert_eq!(scale_tick_to_ppq960(192, 384), Ok(480));
    assert!(scale_tick_to_ppq960(100, 0).is_err());
    assert!(scale_tick_to_ppq960(100, 9601).is_err());
}

#[test]
fn pitch_bend_14bit_round_trip() {
    let samples = [-8192_i16, -4096, -1, 0, 1, 4096, 8191];
    for val in samples {
        let encoded = encode_pitch_bend_14bit(val);
        assert!(encoded.is_ok());
        if let Ok((lsb, msb)) = encoded {
            assert_eq!(decode_pitch_bend_14bit(lsb, msb), Ok(val));
        }
    }
    assert!(encode_pitch_bend_14bit(-8193).is_err());
    assert!(encode_pitch_bend_14bit(8192).is_err());
    assert!(decode_pitch_bend_14bit(128, 64).is_err());
    assert!(decode_pitch_bend_14bit(0, 128).is_err());
    if let Ok(semi) = pitch_bend_to_semitones(8191, 2) {
        assert!((semi - 2.0).abs() < 1e-9);
    }
    assert!(pitch_bend_to_semitones(0, 0).is_err());
}

#[test]
fn basic_chase_ordering_and_boundary_semantics() {
    let cfg = default_studio_config();
    let events = vec![
        ev(
            1,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 0,
                value: 4,
            },
        ),
        ev(
            2,
            1,
            0,
            100,
            0,
            ChaseEventKind::ControlChange {
                controller: 32,
                value: 2,
            },
        ),
        ev(
            3,
            1,
            0,
            200,
            0,
            ChaseEventKind::ProgramChange { program: 42 },
        ),
        ev(
            4,
            1,
            0,
            480,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 90,
            },
        ),
        ev(
            5,
            1,
            0,
            480,
            1,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 110,
            },
        ),
        ev(6, 1, 0, 480, 0, ChaseEventKind::PitchBend { value: 2048 }),
        ev(
            7,
            1,
            0,
            960,
            0,
            ChaseEventKind::ControlChange {
                controller: 64,
                value: 127,
            },
        ),
        ev(
            8,
            1,
            0,
            960,
            0,
            ChaseEventKind::ChannelPressure { pressure: 80 },
        ),
        ev(
            9,
            1,
            0,
            1200,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 10,
            },
        ),
    ];

    let plan = plan_transport_jump_chase(
        &events,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 960),
        &cfg,
    );
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(verify_replay_plan(&plan, &cfg).is_ok());
        let kinds: Vec<ChaseEventKind> = plan.commands.iter().map(|c| c.kind).collect();
        let idx_ano = kinds.iter().position(|k| *k == ChaseEventKind::AllNotesOff);
        let idx_msb = kinds.iter().position(|k| {
            *k == ChaseEventKind::ControlChange {
                controller: 0,
                value: 4,
            }
        });
        let idx_lsb = kinds.iter().position(|k| {
            *k == ChaseEventKind::ControlChange {
                controller: 32,
                value: 2,
            }
        });
        let idx_pc = kinds
            .iter()
            .position(|k| *k == ChaseEventKind::ProgramChange { program: 42 });
        let idx_cc11 = kinds.iter().position(|k| {
            *k == ChaseEventKind::ControlChange {
                controller: 11,
                value: 110,
            }
        });
        let idx_pb = kinds
            .iter()
            .position(|k| *k == ChaseEventKind::PitchBend { value: 2048 });
        let idx_sus = kinds.iter().position(|k| {
            *k == ChaseEventKind::ControlChange {
                controller: 64,
                value: 127,
            }
        });
        assert!(idx_ano < idx_msb);
        assert!(idx_msb < idx_lsb);
        assert!(idx_lsb < idx_pc);
        assert!(idx_pc < idx_cc11);
        assert!(idx_cc11 < idx_pb);
        assert!(idx_pb < idx_sus);

        let key = TrackChannelKey {
            track_id: TrackId(1),
            channel: 0,
        };
        if let Some(ch) = plan.resulting_state.channels.get(&key) {
            assert_eq!(ch.cc.get(&11), Some(&110));
            assert_eq!(ch.pitch_bend, 2048);
            assert_eq!(ch.channel_pressure, 80);
            assert!(ch.sustain_down);
            assert_eq!(ch.program, Some(42));
            assert_eq!(ch.bank_msb, Some(4));
            assert_eq!(ch.bank_lsb, Some(2));
        } else {
            assert!(false);
        }
    }

    let mut excl_cfg = default_studio_config();
    excl_cfg.include_boundary_tick = false;
    let excl_plan = plan_transport_jump_chase(
        &events,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 960),
        &excl_cfg,
    );
    assert!(excl_plan.is_ok());
    if let Ok(plan) = excl_plan {
        let key = TrackChannelKey {
            track_id: TrackId(1),
            channel: 0,
        };
        if let Some(ch) = plan.resulting_state.channels.get(&key) {
            assert!(!ch.sustain_down);
            assert_eq!(ch.channel_pressure, 0);
        }
    }
}

#[test]
fn rpn_nrpn_and_boundary_null_reset() {
    let cfg = default_studio_config();
    let events = vec![
        ev(
            1,
            2,
            1,
            100,
            0,
            ChaseEventKind::Rpn {
                msb: 0,
                lsb: 0,
                data_msb: 12,
                data_lsb: Some(0),
            },
        ),
        ev(
            2,
            2,
            1,
            200,
            0,
            ChaseEventKind::Nrpn {
                msb: 1,
                lsb: 8,
                data_msb: 64,
                data_lsb: None,
            },
        ),
    ];
    let plan = plan_transport_jump_chase(
        &events,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 480),
        &cfg,
    );
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(verify_replay_plan(&plan, &cfg).is_ok());
        let null_cmds = plan
            .commands
            .iter()
            .filter(|c| c.phase == ReplayPhase::BoundaryNull)
            .count();
        assert_eq!(null_cmds, 4);
    }
}

#[test]
fn diff_from_live_state_and_reset_policies() {
    let mut cfg = default_live_config();
    cfg.emit_all_notes_off_on_jump = false;
    let events = vec![
        ev(
            1,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 7,
                value: 100,
            },
        ),
        ev(
            2,
            1,
            0,
            100,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 64,
            },
        ),
    ];
    let mut live = LiveMidiState::default();
    let key = TrackChannelKey {
        track_id: TrackId(1),
        channel: 0,
    };
    let mut ch = ChannelState::default();
    ch.cc.insert(7, 100);
    ch.pitch_bend = 1024;
    live.channels.insert(key, ch);

    let plan = plan_transport_jump_chase(&events, &[], &live, &empty_req(0, 480), &cfg);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(verify_replay_plan(&plan, &cfg).is_ok());
        assert_eq!(plan.stats.skipped_unchanged, 1);
        assert_eq!(plan.commands.len(), 2);
        let diffs = diff_live_states(&live, &plan.resulting_state);
        assert!(!diffs.is_empty());
    }

    let mut reset_cfg = default_studio_config();
    reset_cfg.jump_policy = JumpReplayPolicy::ResetOnly;
    let reset_plan = plan_transport_jump_chase(&events, &[], &live, &empty_req(480, 0), &reset_cfg);
    assert!(reset_plan.is_ok());
    if let Ok(plan) = reset_plan {
        assert_eq!(plan.commands.len(), 2);
        let applied = apply_replay_plan(&live, &plan);
        if let Some(state) = applied.channels.get(&key) {
            assert_eq!(state.pitch_bend, 0);
        }
    }
}

#[test]
fn interpolation_for_continuous_events_keeps_pedals_discrete() {
    let mut cfg = default_studio_config();
    cfg.emit_all_notes_off_on_jump = false;
    cfg.curve_step_interpolation_ticks = 960;
    let events = vec![
        ev(
            1,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 0,
            },
        ),
        ev(
            2,
            1,
            0,
            960,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 100,
            },
        ),
        ev(3, 1, 0, 0, 0, ChaseEventKind::PitchBend { value: -4000 }),
        ev(4, 1, 0, 960, 0, ChaseEventKind::PitchBend { value: 4000 }),
        ev(
            5,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 64,
                value: 0,
            },
        ),
        ev(
            6,
            1,
            0,
            960,
            0,
            ChaseEventKind::ControlChange {
                controller: 64,
                value: 127,
            },
        ),
    ];
    let plan = plan_transport_jump_chase(
        &events,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 480),
        &cfg,
    );
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert!(verify_replay_plan(&plan, &cfg).is_ok());
        assert_eq!(plan.stats.interpolated_commands, 2);
        let key = TrackChannelKey {
            track_id: TrackId(1),
            channel: 0,
        };
        if let Some(ch) = plan.resulting_state.channels.get(&key) {
            assert_eq!(ch.cc.get(&11), Some(&50));
            assert_eq!(ch.pitch_bend, 0);
            assert_eq!(ch.cc.get(&64), Some(&0));
        }
    }
}

#[test]
fn active_channel_scope_and_minimal_pedal_preset() {
    let mut cfg = default_minimal_pedal_config();
    cfg.only_chase_active_channels = true;
    let events = vec![
        ev(
            1,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 64,
                value: 80,
            },
        ),
        ev(
            2,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 11,
                value: 50,
            },
        ),
        ev(
            3,
            2,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 64,
                value: 127,
            },
        ),
    ];
    let active = vec![ActiveNoteSpan {
        track_id: TrackId(1),
        channel: 0,
        pitch: 60,
        start_tick: 100,
        end_tick: 900,
    }];
    let plan = plan_transport_jump_chase(
        &events,
        &active,
        &LiveMidiState::default(),
        &empty_req(0, 480),
        &cfg,
    );
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.stats.out_of_scope_events, 1);
        assert_eq!(plan.stats.ignored_events, 1);
        let key = TrackChannelKey {
            track_id: TrackId(1),
            channel: 0,
        };
        if let Some(ch) = plan.resulting_state.channels.get(&key) {
            assert_eq!(ch.cc.get(&64), Some(&127));
            assert!(ch.sustain_down);
        }
    }
}

#[test]
fn loop_wrap_determinism_and_tamper_detection() {
    let cfg = default_studio_config();
    let events = vec![
        ev(
            1,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 7,
                value: 95,
            },
        ),
        ev(
            2,
            1,
            0,
            1920,
            0,
            ChaseEventKind::ControlChange {
                controller: 7,
                value: 40,
            },
        ),
        ev(
            3,
            1,
            0,
            480,
            0,
            ChaseEventKind::ControlChange {
                controller: 123,
                value: 0,
            },
        ),
    ];
    let region = LoopRegion {
        start_tick: 960,
        end_tick: 3840,
        enabled: true,
    };
    let plan_a = plan_loop_wrap_chase(&events, &[], &LiveMidiState::default(), region, &cfg);
    let plan_b = plan_loop_wrap_chase(&events, &[], &LiveMidiState::default(), region, &cfg);
    assert!(plan_a.is_ok());
    assert!(plan_b.is_ok());
    if let (Ok(a), Ok(b)) = (plan_a, plan_b) {
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.commands, b.commands);
        assert_eq!(a.reason, JumpReason::LoopWrap);
        assert_eq!(a.stats.ignored_events, 1);

        let mut tampered = a.clone();
        tampered.fingerprint ^= 1;
        assert!(matches!(
            verify_replay_plan(&tampered, &cfg),
            Err(ChaseError::FingerprintMismatch { .. })
        ));
    }

    let bad_region = LoopRegion {
        start_tick: 960,
        end_tick: 960,
        enabled: true,
    };
    assert!(
        plan_loop_wrap_chase(&events, &[], &LiveMidiState::default(), bad_region, &cfg).is_err()
    );
}

#[test]
fn chinese_error_messages_and_duplicate_detection() {
    let cfg = default_studio_config();
    let dup = vec![
        ev(
            7,
            1,
            0,
            0,
            0,
            ChaseEventKind::ControlChange {
                controller: 7,
                value: 100,
            },
        ),
        ev(
            7,
            1,
            0,
            10,
            0,
            ChaseEventKind::ControlChange {
                controller: 7,
                value: 90,
            },
        ),
    ];
    let err = plan_transport_jump_chase(
        &dup,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 100),
        &cfg,
    );
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("重复的事件编号"));
    }

    let bad_ch = vec![ev(1, 1, 16, 0, 0, ChaseEventKind::PitchBend { value: 0 })];
    let err2 = plan_transport_jump_chase(
        &bad_ch,
        &[],
        &LiveMidiState::default(),
        &empty_req(0, 100),
        &cfg,
    );
    assert!(err2.is_err());
    if let Err(e) = err2 {
        let msg = e.to_string();
        assert!(msg.contains("无效的 MIDI 通道"));
    }
}
