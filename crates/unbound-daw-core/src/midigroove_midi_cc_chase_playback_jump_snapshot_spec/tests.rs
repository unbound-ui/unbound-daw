use super::{
    ChasePolicy, ChasedMessage, ChasedMessageKind, MidiChaseError, MidiChaseEvent,
    MidiChaseTimeline,
};

#[test]
fn validates_midi_ranges_and_reports_chinese_errors() {
    let ch_err = MidiChaseEvent::control_change(0, 1, 16, 7, 100);
    assert_eq!(ch_err, Err(MidiChaseError::ChannelOutOfRange(16)));
    if let Err(err) = ch_err {
        assert!(err.to_string().contains("通道"));
    }

    let cc_err = MidiChaseEvent::control_change(0, 1, 0, 128, 100);
    assert_eq!(cc_err, Err(MidiChaseError::ControllerOutOfRange(128)));

    let val_err = MidiChaseEvent::control_change(0, 1, 0, 7, 128);
    assert_eq!(val_err, Err(MidiChaseError::DataValueOutOfRange(128)));

    let pgm_err = MidiChaseEvent::program_change(0, 1, 0, 128);
    assert_eq!(pgm_err, Err(MidiChaseError::ProgramOutOfRange(128)));

    let bend_low = MidiChaseEvent::pitch_bend(0, 1, 0, -8193);
    assert_eq!(bend_low, Err(MidiChaseError::PitchBendOutOfRange(-8193)));

    let bend_high = MidiChaseEvent::pitch_bend(0, 1, 0, 8192);
    assert_eq!(bend_high, Err(MidiChaseError::PitchBendOutOfRange(8192)));
}

#[test]
fn rebuilds_deterministic_ordered_snapshot_on_forward_jump() {
    let policy = ChasePolicy::default_playback_jump();
    let events = vec![
        MidiChaseEvent::control_change(120, 4, 0, 74, 90).ok(),
        MidiChaseEvent::program_change(0, 3, 0, 42).ok(),
        MidiChaseEvent::control_change(0, 2, 0, 32, 5).ok(),
        MidiChaseEvent::control_change(0, 1, 0, 0, 1).ok(),
        MidiChaseEvent::pitch_bend(240, 5, 0, 2048).ok(),
        MidiChaseEvent::channel_pressure(360, 6, 0, 64).ok(),
        MidiChaseEvent::control_change(480, 7, 0, 74, 120).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let snap = timeline.rebuild_snapshot_at(400, &policy);
        assert!(snap.is_ok());
        if let Ok(snap) = snap {
            assert_eq!(snap.processed_events, 6);
            assert_eq!(snap.skipped_events, 0);
            let ordered = snap.to_ordered_messages();
            assert_eq!(
                ordered,
                vec![
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::BankSelectMsb(1),
                    },
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::BankSelectLsb(5),
                    },
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::ProgramChange(42),
                    },
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::ControlChange {
                            controller: 74,
                            value: 90,
                        },
                    },
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::PitchBend(2048),
                    },
                    ChasedMessage {
                        channel: 0,
                        kind: ChasedMessageKind::ChannelPressure(64),
                    },
                ]
            );
        }
    }
}

#[test]
fn respects_sequence_tie_breaker_and_target_tick_inclusion() {
    let mut policy = ChasePolicy::default_playback_jump();
    let events = vec![
        MidiChaseEvent::control_change(100, 1, 1, 11, 20).ok(),
        MidiChaseEvent::control_change(100, 2, 1, 11, 95).ok(),
        MidiChaseEvent::control_change(200, 3, 1, 11, 110).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let inclusive = timeline.rebuild_snapshot_at(200, &policy);
        assert!(inclusive.is_ok());
        if let Ok(snap) = inclusive {
            let state = snap.channel_state(1);
            assert_eq!(state.and_then(|s| s.control_changes.get(&11)), Some(&110));
        }

        policy.include_target_tick = false;
        let exclusive = timeline.rebuild_snapshot_at(200, &policy);
        assert!(exclusive.is_ok());
        if let Ok(snap) = exclusive {
            let state = snap.channel_state(1);
            assert_eq!(state.and_then(|s| s.control_changes.get(&11)), Some(&95));
        }
    }
}

#[test]
fn rejects_duplicate_sequence_at_same_tick() {
    let policy = ChasePolicy::default_playback_jump();
    let events = vec![
        MidiChaseEvent::control_change(100, 7, 0, 1, 10).ok(),
        MidiChaseEvent::control_change(100, 7, 0, 1, 20).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let res = MidiChaseTimeline::from_events(events, &policy);
    assert_eq!(
        res,
        Err(MidiChaseError::DuplicateSequenceAtTick {
            tick: 100,
            sequence: 7,
        })
    );
}

#[test]
fn handles_reset_all_controllers_preservation_policy() {
    let mut policy = ChasePolicy::default_playback_jump();
    let events = vec![
        MidiChaseEvent::control_change(0, 1, 2, 0, 3).ok(),
        MidiChaseEvent::control_change(0, 2, 2, 32, 9).ok(),
        MidiChaseEvent::control_change(0, 3, 2, 7, 100).ok(),
        MidiChaseEvent::control_change(0, 4, 2, 10, 64).ok(),
        MidiChaseEvent::control_change(0, 5, 2, 64, 127).ok(),
        MidiChaseEvent::control_change(0, 6, 2, 74, 80).ok(),
        MidiChaseEvent::program_change(0, 7, 2, 15).ok(),
        MidiChaseEvent::pitch_bend(10, 8, 2, 4096).ok(),
        MidiChaseEvent::channel_pressure(20, 9, 2, 77).ok(),
        MidiChaseEvent::reset_all_controllers(100, 10, 2).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let snap = timeline.rebuild_snapshot_at(150, &policy);
        assert!(snap.is_ok());
        if let Ok(snap) = snap {
            assert_eq!(snap.reset_events, 1);
            let state = snap.channel_state(2);
            assert!(state.is_some());
            if let Some(state) = state {
                assert_eq!(state.control_changes.get(&0), Some(&3));
                assert_eq!(state.control_changes.get(&32), Some(&9));
                assert_eq!(state.control_changes.get(&7), Some(&100));
                assert_eq!(state.control_changes.get(&10), Some(&64));
                assert_eq!(state.control_changes.get(&64), None);
                assert_eq!(state.control_changes.get(&74), None);
                assert_eq!(state.program, Some(15));
                assert_eq!(state.pitch_bend, Some(0));
                assert_eq!(state.channel_pressure, None);
            }
        }

        policy.preserve_program_on_reset = false;
        let snap_clear_pgm = timeline.rebuild_snapshot_at(150, &policy);
        assert!(snap_clear_pgm.is_ok());
        if let Ok(snap) = snap_clear_pgm {
            let state = snap.channel_state(2);
            assert_eq!(state.and_then(|s| s.program), None);
        }
    }
}

#[test]
fn excludes_panic_controllers_and_disabled_categories() {
    let mut policy = ChasePolicy::default_playback_jump();
    policy.chase_channel_pressure = false;
    let events = vec![
        MidiChaseEvent::control_change(0, 1, 0, 120, 0).ok(),
        MidiChaseEvent::control_change(0, 2, 0, 123, 0).ok(),
        MidiChaseEvent::control_change(0, 3, 0, 1, 55).ok(),
        MidiChaseEvent::channel_pressure(10, 4, 0, 88).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let snap = timeline.rebuild_snapshot_at(50, &policy);
        assert!(snap.is_ok());
        if let Ok(snap) = snap {
            assert_eq!(snap.processed_events, 1);
            assert_eq!(snap.skipped_events, 3);
            let ordered = snap.to_ordered_messages();
            assert_eq!(
                ordered,
                vec![ChasedMessage {
                    channel: 0,
                    kind: ChasedMessageKind::ControlChange {
                        controller: 1,
                        value: 55,
                    },
                }]
            );
        }
    }
}

#[test]
fn computes_backward_jump_delta_and_resets_stale_states() {
    let policy = ChasePolicy::default_playback_jump();
    let events = vec![
        MidiChaseEvent::control_change(100, 1, 0, 7, 90).ok(),
        MidiChaseEvent::control_change(200, 2, 0, 64, 127).ok(),
        MidiChaseEvent::pitch_bend(250, 3, 0, -3000).ok(),
        MidiChaseEvent::channel_pressure(260, 4, 0, 45).ok(),
        MidiChaseEvent::control_change(300, 5, 0, 7, 115).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let late = timeline.rebuild_snapshot_at(400, &policy);
        assert!(late.is_ok());
        if let Ok(late) = late {
            let delta = timeline.rebuild_jump_delta(&late, 150, &policy);
            assert!(delta.is_ok());
            if let Ok(delta) = delta {
                assert!(delta.is_backward_jump);
                assert_eq!(delta.from_tick, 400);
                assert_eq!(delta.to_tick, 150);
                assert!(
                    delta
                        .cleared_controllers
                        .get(&0)
                        .is_some_and(|set| set.contains(&64))
                );
                assert!(delta.reset_pitch_bend_channels.contains(&0));
                assert!(delta.reset_pressure_channels.contains(&0));
                assert_eq!(
                    delta.delta_messages,
                    vec![
                        ChasedMessage {
                            channel: 0,
                            kind: ChasedMessageKind::ControlChange {
                                controller: 7,
                                value: 90,
                            },
                        },
                        ChasedMessage {
                            channel: 0,
                            kind: ChasedMessageKind::PitchBend(0),
                        },
                        ChasedMessage {
                            channel: 0,
                            kind: ChasedMessageKind::ChannelPressure(0),
                        },
                    ]
                );
            }
        }
    }
}

#[test]
fn enforces_policy_and_emission_limits() {
    let mut policy = ChasePolicy::default_playback_jump();
    policy.max_emitted_messages = 0;
    assert!(matches!(
        policy.validate(),
        Err(MidiChaseError::InvalidPolicy(_))
    ));

    policy.max_emitted_messages = 1;
    let events = vec![
        MidiChaseEvent::control_change(0, 1, 0, 1, 10).ok(),
        MidiChaseEvent::control_change(0, 2, 0, 2, 20).ok(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();

    let timeline = MidiChaseTimeline::from_events(events, &policy);
    assert!(timeline.is_ok());
    if let Ok(timeline) = timeline {
        let res = timeline.rebuild_snapshot_at(10, &policy);
        assert_eq!(
            res,
            Err(MidiChaseError::EmittedMessageLimitExceeded { max: 1, actual: 2 })
        );
    }
}
