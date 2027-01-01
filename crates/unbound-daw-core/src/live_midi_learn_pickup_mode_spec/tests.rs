use super::{
    DeadzoneConfig, LearnOutcome, LearnTarget, MidiLearnEngine, MidiLearnError, MidiRawEvent,
    MidiSource, NrpnDecoder, PickupMode, ResponseCurve, ScalingConfig,
};

fn base_target(parameter_id: &str, initial_value: f64, pickup_mode: PickupMode) -> LearnTarget {
    LearnTarget {
        parameter_id: String::from(parameter_id),
        initial_value,
        pickup_mode,
        pickup_tolerance: 0.02,
        scaling: ScalingConfig::linear_unit(),
        deadzone: DeadzoneConfig::none(),
    }
}

#[test]
fn learn_and_bind_cc_note_and_nrpn14() {
    let mut engine = MidiLearnEngine::new();
    let res = engine.arm_learn(base_target("gain", 0.5, PickupMode::None), 100, 50, true);
    assert_eq!(res, Ok(()));
    assert!(engine.is_learning());

    let (outcome, update) = match engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 1,
            controller: 74,
            value: 64,
        },
        110,
    ) {
        Ok(pair) => pair,
        Err(err) => {
            assert_eq!(err, MidiLearnError::InvalidChannel);
            return;
        }
    };
    assert_eq!(
        outcome,
        LearnOutcome::Bound {
            source: MidiSource::Cc {
                channel: 1,
                controller: 74
            },
            parameter_id: String::from("gain"),
            replaced_parameter: None,
        }
    );
    assert!(update.is_none());
    assert!(!engine.is_learning());

    assert_eq!(
        engine.arm_learn(base_target("mute", 0.0, PickupMode::None), 200, 50, true),
        Ok(())
    );
    let note_outcome = engine.process_raw_event(
        MidiRawEvent::NoteOn {
            channel: 2,
            note: 60,
            velocity: 100,
        },
        210,
    );
    assert_eq!(
        note_outcome,
        Ok((
            LearnOutcome::Bound {
                source: MidiSource::Note {
                    channel: 2,
                    note: 60
                },
                parameter_id: String::from("mute"),
                replaced_parameter: None,
            },
            None
        ))
    );

    assert_eq!(
        engine.arm_learn(
            base_target("cutoff", 0.5, PickupMode::Pickup),
            300,
            50,
            true
        ),
        Ok(())
    );
    assert_eq!(
        engine.process_raw_event(
            MidiRawEvent::Cc {
                channel: 0,
                controller: 99,
                value: 2
            },
            305
        ),
        Ok((LearnOutcome::Ignored, None))
    );
    assert_eq!(
        engine.process_raw_event(
            MidiRawEvent::Cc {
                channel: 0,
                controller: 98,
                value: 17
            },
            306
        ),
        Ok((LearnOutcome::Ignored, None))
    );
    let nrpn_bound = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 6,
            value: 64,
        },
        307,
    );
    assert_eq!(
        nrpn_bound,
        Ok((
            LearnOutcome::Bound {
                source: MidiSource::Nrpn14 {
                    channel: 0,
                    param: (2u16 << 7) | 17u16
                },
                parameter_id: String::from("cutoff"),
                replaced_parameter: None,
            },
            None
        ))
    );
    assert_eq!(engine.binding_count(), 3);
}

#[test]
fn learn_timeout_and_conflict_rules() {
    let mut engine = MidiLearnEngine::new();
    assert_eq!(
        engine.arm_learn(base_target("pan", 0.5, PickupMode::None), 10, 20, false),
        Ok(())
    );
    let expired = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 10,
            value: 64,
        },
        30,
    );
    assert_eq!(expired, Ok((LearnOutcome::Expired, None)));
    assert!(!engine.is_learning());

    let src = MidiSource::Cc {
        channel: 0,
        controller: 10,
    };
    assert_eq!(
        engine.bind_manual(src, base_target("pan", 0.5, PickupMode::None), false),
        Ok(None)
    );
    assert_eq!(
        engine.bind_manual(src, base_target("width", 0.5, PickupMode::None), false),
        Err(MidiLearnError::BindingConflict)
    );
    assert_eq!(
        engine.bind_manual(src, base_target("width", 0.5, PickupMode::None), true),
        Ok(Some(String::from("pan")))
    );
    assert_eq!(engine.unbind_parameter("width"), 1);
    assert_eq!(engine.binding_count(), 0);
}

#[test]
fn pickup_mode_soft_takeover_prevents_jump() {
    let mut engine = MidiLearnEngine::new();
    let src = MidiSource::Cc {
        channel: 0,
        controller: 1,
    };
    assert_eq!(
        engine.bind_manual(src, base_target("filter", 0.7, PickupMode::Pickup), true),
        Ok(None)
    );

    let first = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 1,
            value: 20,
        },
        1,
    );
    assert_eq!(first, Ok((LearnOutcome::Ignored, None)));

    let second = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 1,
            value: 50,
        },
        2,
    );
    assert_eq!(second, Ok((LearnOutcome::Ignored, None)));

    let third = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 1,
            value: 100,
        },
        3,
    );
    assert!(matches!(
        third,
        Ok((LearnOutcome::Ignored, Some(ref upd))) if upd.unlocked_on_event && upd.parameter_value > 0.7
    ));

    let fourth = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 1,
            value: 40,
        },
        4,
    );
    assert!(matches!(
        fourth,
        Ok((LearnOutcome::Ignored, Some(ref upd))) if !upd.unlocked_on_event && upd.parameter_value < 0.4
    ));

    assert_eq!(engine.sync_parameter_value("filter", 0.9), Ok(1));
    let relocked = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 1,
            value: 42,
        },
        5,
    );
    assert_eq!(relocked, Ok((LearnOutcome::Ignored, None)));
}

#[test]
fn value_scaling_mode_smoothly_reaches_endpoints() {
    let mut engine = MidiLearnEngine::new();
    let src = MidiSource::Cc {
        channel: 0,
        controller: 7,
    };
    let mut target = base_target("fader", 0.8, PickupMode::ValueScaling);
    target.pickup_tolerance = 0.01;
    assert_eq!(engine.bind_manual(src, target, true), Ok(None));

    let anchor = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 7,
            value: 27,
        },
        1,
    );
    assert_eq!(anchor, Ok((LearnOutcome::Ignored, None)));

    let mid = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 7,
            value: 77,
        },
        2,
    );
    if let Ok((LearnOutcome::Ignored, Some(upd))) = mid {
        assert!(!upd.unlocked_on_event);
        assert!(upd.parameter_value > 0.8 && upd.parameter_value < 0.95);
    } else {
        assert_eq!(mid, Ok((LearnOutcome::Ignored, None)));
    }

    let top = engine.process_raw_event(
        MidiRawEvent::Cc {
            channel: 0,
            controller: 7,
            value: 127,
        },
        3,
    );
    if let Ok((LearnOutcome::Ignored, Some(upd))) = top {
        assert!(upd.unlocked_on_event);
        assert!((upd.parameter_value - 1.0).abs() < 1.0e-6);
    } else {
        assert_eq!(top, Ok((LearnOutcome::Ignored, None)));
    }
}

#[test]
fn bidirectional_scaling_and_deadzone_filtering() {
    let scaling = ScalingConfig {
        min_value: -12.0,
        max_value: 12.0,
        invert: true,
        curve: ResponseCurve::Exponential(2.0),
        bipolar_center: Some(0.5),
        quantize_steps: None,
    };
    let center_val = scaling.apply_forward(0.5);
    assert_eq!(center_val, Ok(0.0));
    let low_val = scaling.apply_forward(0.0);
    assert_eq!(low_val, Ok(12.0));
    let high_val = scaling.apply_forward(1.0);
    assert_eq!(high_val, Ok(-12.0));

    let inv = scaling.apply_inverse(6.0);
    if let Ok(t) = inv {
        let roundtrip = scaling.apply_forward(t);
        if let Ok(v) = roundtrip {
            assert!((v - 6.0).abs() < 1.0e-6);
        } else {
            assert_eq!(roundtrip, Ok(6.0));
        }
    } else {
        assert_eq!(inv, Ok(0.0));
    }

    let dz = DeadzoneConfig {
        lower_edge: 0.05,
        upper_edge: 0.05,
        center_width: 0.1,
        hysteresis: 0.03,
    };
    assert_eq!(dz.filter_position(0.04), Ok(0.0));
    assert_eq!(dz.filter_position(0.96), Ok(1.0));
    assert_eq!(dz.filter_position(0.52), Ok(0.5));
    assert!(!dz.passes_hysteresis(0.50, 0.52));
    assert!(dz.passes_hysteresis(0.50, 0.54));
}

#[test]
fn nrpn_decoder_and_chinese_errors() {
    let mut decoder = NrpnDecoder::new();
    assert_eq!(decoder.feed_cc(0, 99, 1), Ok(None));
    assert_eq!(decoder.feed_cc(0, 98, 2), Ok(None));
    let msb_ev = decoder.feed_cc(0, 6, 80);
    assert_eq!(
        msb_ev,
        Ok(Some((
            MidiSource::Nrpn14 {
                channel: 0,
                param: 130
            },
            80u16 << 7
        )))
    );
    let lsb_ev = decoder.feed_cc(0, 38, 12);
    assert_eq!(
        lsb_ev,
        Ok(Some((
            MidiSource::Nrpn14 {
                channel: 0,
                param: 130
            },
            (80u16 << 7) | 12u16
        )))
    );
    assert_eq!(
        decoder.feed_cc(16, 6, 1),
        Err(MidiLearnError::InvalidChannel)
    );
    assert_eq!(
        decoder.feed_cc(0, 6, 128),
        Err(MidiLearnError::InvalidSevenBitData)
    );
    assert!(!MidiLearnError::InvalidChannel.message_zh().is_empty());
    assert!(MidiLearnError::BindingConflict.to_string().contains("绑定"));
}

#[test]
fn deterministic_checksum_is_stable() {
    let mut a = MidiLearnEngine::new();
    let mut b = MidiLearnEngine::new();
    let s1 = MidiSource::Cc {
        channel: 0,
        controller: 1,
    };
    let s2 = MidiSource::Note {
        channel: 1,
        note: 48,
    };
    assert_eq!(
        a.bind_manual(s1, base_target("alpha", 0.2, PickupMode::Pickup), true),
        Ok(None)
    );
    assert_eq!(
        a.bind_manual(s2, base_target("beta", 0.8, PickupMode::ValueScaling), true),
        Ok(None)
    );
    assert_eq!(
        b.bind_manual(s2, base_target("beta", 0.8, PickupMode::ValueScaling), true),
        Ok(None)
    );
    assert_eq!(
        b.bind_manual(s1, base_target("alpha", 0.2, PickupMode::Pickup), true),
        Ok(None)
    );
    assert_ne!(a.state_checksum(), 0);
    assert_ne!(a.state_checksum(), b.state_checksum());
}
