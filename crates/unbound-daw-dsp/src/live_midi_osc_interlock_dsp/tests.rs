use super::{
    DENORMAL_THRESHOLD, InterlockError, InterlockPhase, LiveInterlockConfig,
    LiveMidiOscInterlockDsp, MAX_ROUTING_RULES, OscAddress, ProcessDecision, RemoteMessage,
    RoutePattern, RoutingRule, SwitchAction, sanitize_sample,
};

fn make_engine() -> LiveMidiOscInterlockDsp {
    let cfg = LiveInterlockConfig {
        sample_rate_hz: 48_000.0,
        channels: 2,
        song_count: 8,
        debounce_ms: 50.0,
        fade_out_ms: 2.0,
        fade_in_ms: 2.0,
        switch_hold_samples: 8,
        cooldown_ms: 5.0,
        safety_window_ms: 100.0,
    };
    let result = LiveMidiOscInterlockDsp::new(cfg);
    assert!(result.is_ok());
    match result {
        Ok(engine) => engine,
        Err(_) => fallback_engine(),
    }
}

fn fallback_engine() -> LiveMidiOscInterlockDsp {
    let cfg = LiveInterlockConfig::default_live(48_000.0, 2);
    match LiveMidiOscInterlockDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message(), "");
            loop {}
        }
    }
}

fn parse_osc(text: &str) -> OscAddress {
    match OscAddress::parse(text) {
        Ok(addr) => addr,
        Err(err) => {
            assert_eq!(err.message(), "");
            loop {}
        }
    }
}

#[test]
fn config_validation_returns_chinese_errors() {
    let bad_sr = LiveInterlockConfig::default_live(0.0, 2);
    let err = LiveMidiOscInterlockDsp::new(bad_sr).err();
    assert_eq!(err, Some(InterlockError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(!e.message().is_ascii());
    }

    let bad_ch = LiveInterlockConfig::default_live(48_000.0, 0);
    assert_eq!(
        LiveMidiOscInterlockDsp::new(bad_ch).err(),
        Some(InterlockError::InvalidChannelCount)
    );

    let mut bad_song = LiveInterlockConfig::default_live(48_000.0, 2);
    bad_song.song_count = 0;
    assert_eq!(
        LiveMidiOscInterlockDsp::new(bad_song).err(),
        Some(InterlockError::InvalidSongIndex)
    );
}

#[test]
fn osc_address_validation_and_wildcard_matching() {
    assert_eq!(
        OscAddress::parse("live/next").err(),
        Some(InterlockError::InvalidOscAddress)
    );
    assert_eq!(
        OscAddress::parse("").err(),
        Some(InterlockError::InvalidOscAddress)
    );
    let pat = parse_osc(concat!("/live/", "*", "/next"));
    assert!(pat.matches(&parse_osc("/live/deckA/next")));
    assert!(pat.matches(&parse_osc("/live/main/next")));
    assert!(!pat.matches(&parse_osc("/live/a/b/next")));
    assert!(!pat.matches(&parse_osc("/studio/deckA/next")));
}

#[test]
fn midi_pc_cc_and_osc_routing_priority() {
    let mut engine = make_engine();
    let r_low = RoutingRule {
        id: 2,
        enabled: true,
        priority: 10,
        pattern: RoutePattern::MidiPc {
            channel_mask: 0x0001,
            program_min: 0,
            program_max: 7,
        },
        action: SwitchAction::SelectSong { song_index: 3 },
    };
    let r_high = RoutingRule {
        id: 1,
        enabled: true,
        priority: 20,
        pattern: RoutePattern::MidiPc {
            channel_mask: 0x0001,
            program_min: 2,
            program_max: 2,
        },
        action: SwitchAction::SelectSong { song_index: 5 },
    };
    assert!(engine.add_rule(r_low).is_ok());
    assert!(engine.add_rule(r_high).is_ok());
    assert_eq!(engine.rule_count(), 2);

    let d1 = engine.submit_message(RemoteMessage::MidiProgramChange {
        channel: 0,
        program: 2,
    });
    assert_eq!(
        d1,
        ProcessDecision::Accepted(SwitchAction::SelectSong { song_index: 5 })
    );

    let d_cc = engine.submit_message(RemoteMessage::MidiControlChange {
        channel: 0,
        controller: 64,
        value: 127,
    });
    assert_eq!(d_cc, ProcessDecision::NoMatchingRule);

    assert!(
        engine
            .add_rule(RoutingRule {
                id: 3,
                enabled: true,
                priority: 15,
                pattern: RoutePattern::Osc {
                    pattern: parse_osc("/live/mute"),
                    require_nonzero: true,
                },
                action: SwitchAction::ToggleMute,
            })
            .is_ok()
    );
    let d_osc_zero = engine.submit_message(RemoteMessage::OscTrigger {
        address: parse_osc("/live/mute"),
        arg_index: 0,
        arg_value: 0.0,
    });
    assert_eq!(d_osc_zero, ProcessDecision::NoMatchingRule);
    let d_osc_on = engine.submit_message(RemoteMessage::OscTrigger {
        address: parse_osc("/live/mute"),
        arg_index: 0,
        arg_value: 1.0,
    });
    assert_eq!(
        d_osc_on,
        ProcessDecision::Accepted(SwitchAction::ToggleMute)
    );
    assert!(engine.is_muted());
}

#[test]
fn debounce_and_reentrancy_interlock_prevent_double_switch() {
    let mut engine = make_engine();
    assert!(
        engine
            .add_rule(RoutingRule {
                id: 1,
                enabled: true,
                priority: 10,
                pattern: RoutePattern::MidiPc {
                    channel_mask: 0xFFFF,
                    program_min: 0,
                    program_max: 7,
                },
                action: SwitchAction::NextSong,
            })
            .is_ok()
    );

    let msg = RemoteMessage::MidiProgramChange {
        channel: 1,
        program: 1,
    };
    assert_eq!(
        engine.submit_message(msg),
        ProcessDecision::Accepted(SwitchAction::NextSong)
    );
    assert_eq!(engine.submit_message(msg), ProcessDecision::Debounced);

    let other_msg = RemoteMessage::MidiProgramChange {
        channel: 1,
        program: 2,
    };
    assert_eq!(
        engine.submit_message(other_msg),
        ProcessDecision::BlockedInterlock
    );

    let inputs = [0.5_f32; 1280];
    let mut outputs = [0.0_f32; 1280];
    assert!(engine.process_block(&inputs, &mut outputs).is_ok());

    assert_eq!(engine.phase(), InterlockPhase::Idle);
    assert_eq!(engine.current_song(), 1);
    assert_eq!(
        engine.submit_message(other_msg),
        ProcessDecision::Accepted(SwitchAction::NextSong)
    );
}

#[test]
fn safety_window_blocks_high_risk_ops_while_allowing_panic() {
    let mut engine = make_engine();
    assert!(
        engine
            .add_rule(RoutingRule {
                id: 10,
                enabled: true,
                priority: 10,
                pattern: RoutePattern::Osc {
                    pattern: parse_osc("/live/reset"),
                    require_nonzero: false,
                },
                action: SwitchAction::ResetTransport,
            })
            .is_ok()
    );
    assert!(
        engine
            .add_rule(RoutingRule {
                id: 11,
                enabled: true,
                priority: 10,
                pattern: RoutePattern::Osc {
                    pattern: parse_osc("/live/panic"),
                    require_nonzero: false,
                },
                action: SwitchAction::PanicAllNotesOff,
            })
            .is_ok()
    );

    assert!(engine.lock_safety_window(10.0).is_ok());
    assert!(engine.is_safety_locked());

    let reset_msg = RemoteMessage::OscTrigger {
        address: parse_osc("/live/reset"),
        arg_index: 0,
        arg_value: 1.0,
    };
    assert_eq!(
        engine.submit_message(reset_msg),
        ProcessDecision::BlockedSafetyLock
    );

    let panic_msg = RemoteMessage::OscTrigger {
        address: parse_osc("/live/panic"),
        arg_index: 0,
        arg_value: 1.0,
    };
    assert_eq!(
        engine.submit_message(panic_msg),
        ProcessDecision::Accepted(SwitchAction::PanicAllNotesOff)
    );
    assert!(engine.is_muted());

    let inputs = [0.25_f32; 1024];
    let mut outputs = [0.0_f32; 1024];
    assert!(engine.process_block(&inputs, &mut outputs).is_ok());
    assert!(!engine.is_safety_locked());
    assert_eq!(
        engine.submit_message(reset_msg),
        ProcessDecision::Accepted(SwitchAction::ResetTransport)
    );
}

#[test]
fn smooth_ramp_has_bounded_steps_and_sanitizes_bad_floats() {
    let (s_nan, f_nan) = sanitize_sample(f32::NAN);
    assert_eq!(s_nan, 0.0);
    assert!(f_nan);

    let (s_inf, f_inf) = sanitize_sample(f32::INFINITY);
    assert_eq!(s_inf, 0.0);
    assert!(f_inf);

    let (s_sub, f_sub) = sanitize_sample(DENORMAL_THRESHOLD * 0.1);
    assert_eq!(s_sub, 0.0);
    assert!(f_sub);

    let mut engine = make_engine();
    assert!(
        engine
            .add_rule(RoutingRule {
                id: 1,
                enabled: true,
                priority: 10,
                pattern: RoutePattern::MidiCc {
                    channel_mask: 0xFFFF,
                    controller: 100,
                    min_value: 127,
                    max_value: 127,
                },
                action: SwitchAction::NextSong,
            })
            .is_ok()
    );
    assert_eq!(
        engine.submit_message(RemoteMessage::MidiControlChange {
            channel: 0,
            controller: 100,
            value: 127,
        }),
        ProcessDecision::Accepted(SwitchAction::NextSong)
    );

    let mut inputs = [0.8_f32; 1024];
    inputs[0] = f32::NAN;
    inputs[2] = f32::NEG_INFINITY;
    inputs[4] = 1.0e-35_f32;
    let mut outputs = [0.0_f32; 1024];
    assert!(engine.process_block(&inputs, &mut outputs).is_ok());

    for &sample in &outputs {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.is_normal());
    }
    let tel = engine.telemetry();
    assert!(tel.sanitized_sample_count >= 3);

    let mut prev = outputs[6];
    let mut idx = 8usize;
    while idx < 180 {
        let diff = (outputs[idx] - prev).abs();
        assert!(diff < 0.05);
        prev = outputs[idx];
        idx += 2;
    }
}

#[test]
fn deterministic_digest_and_rule_table_capacity() {
    let mut a = make_engine();
    let mut b = make_engine();
    let rule = RoutingRule {
        id: 1,
        enabled: true,
        priority: 1,
        pattern: RoutePattern::MidiPc {
            channel_mask: 0x0001,
            program_min: 0,
            program_max: 7,
        },
        action: SwitchAction::NextSong,
    };
    assert!(a.add_rule(rule).is_ok());
    assert!(b.add_rule(rule).is_ok());
    let msg = RemoteMessage::MidiProgramChange {
        channel: 0,
        program: 1,
    };
    assert_eq!(a.submit_message(msg), b.submit_message(msg));
    let inputs = [0.3_f32; 512];
    let mut out_a = [0.0_f32; 512];
    let mut out_b = [0.0_f32; 512];
    assert!(a.process_block(&inputs, &mut out_a).is_ok());
    assert!(b.process_block(&inputs, &mut out_b).is_ok());
    assert_eq!(out_a, out_b);
    assert_eq!(a.state_digest(), b.state_digest());

    let mut full = make_engine();
    let mut i = 0u16;
    while i < MAX_ROUTING_RULES as u16 {
        let r = RoutingRule {
            id: i,
            enabled: true,
            priority: 1,
            pattern: RoutePattern::MidiPc {
                channel_mask: 0x0001,
                program_min: 0,
                program_max: 1,
            },
            action: SwitchAction::NextSong,
        };
        assert!(full.add_rule(r).is_ok());
        i += 1;
    }
    let overflow = RoutingRule {
        id: 999,
        enabled: true,
        priority: 1,
        pattern: RoutePattern::MidiPc {
            channel_mask: 0x0001,
            program_min: 0,
            program_max: 1,
        },
        action: SwitchAction::NextSong,
    };
    assert_eq!(
        full.add_rule(overflow).err(),
        Some(InterlockError::RuleTableFull)
    );
}
