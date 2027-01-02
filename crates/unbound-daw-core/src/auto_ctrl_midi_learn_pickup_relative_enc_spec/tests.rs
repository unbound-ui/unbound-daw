use super::*;

#[test]
fn midi_cc_key_validates_bounds() {
    assert_eq!(
        MidiCcKey::new(0, 0).ok(),
        Some(MidiCcKey {
            channel: 0,
            cc_number: 0
        })
    );
    assert_eq!(
        MidiCcKey::new(15, 127).ok(),
        Some(MidiCcKey {
            channel: 15,
            cc_number: 127
        })
    );
    assert_eq!(
        MidiCcKey::new(16, 1),
        Err(MidiLearnSpecError::InvalidChannel(16))
    );
    assert_eq!(
        MidiCcKey::new(0, 128),
        Err(MidiLearnSpecError::InvalidCcNumber(128))
    );
}

#[test]
fn normalize_7bit_and_14bit_values() {
    assert_eq!(normalize_cc_7bit(0), Ok(0.0));
    assert_eq!(normalize_cc_7bit(127), Ok(1.0));
    assert_eq!(
        normalize_cc_7bit(128),
        Err(MidiLearnSpecError::InvalidDataByte(128))
    );
    assert_eq!(normalize_cc_14bit(0, 0), Ok(0.0));
    assert_eq!(normalize_cc_14bit(127, 127), Ok(1.0));
    assert_eq!(
        normalize_cc_14bit(128, 0),
        Err(MidiLearnSpecError::InvalidDataByte(128))
    );
    assert_eq!(
        normalize_cc_14bit(0, 128),
        Err(MidiLearnSpecError::InvalidDataByte(128))
    );
}

#[test]
fn decode_twos_complement_relative_encoder() {
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 0),
        Ok(0)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 1),
        Ok(1)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 63),
        Ok(63)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 64),
        Ok(-64)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 127),
        Ok(-1)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 126),
        Ok(-2)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::TwosComplement, 128),
        Err(MidiLearnSpecError::InvalidDataByte(128))
    );
}

#[test]
fn decode_binary_offset_and_sign_magnitude() {
    assert_eq!(
        decode_relative_raw(RelativeEncoding::BinaryOffset, 64),
        Ok(0)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::BinaryOffset, 65),
        Ok(1)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::BinaryOffset, 63),
        Ok(-1)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::BinaryOffset, 0),
        Ok(-64)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::BinaryOffset, 127),
        Ok(63)
    );

    assert_eq!(
        decode_relative_raw(RelativeEncoding::SignMagnitude, 0),
        Ok(0)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::SignMagnitude, 64),
        Ok(0)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::SignMagnitude, 5),
        Ok(5)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::SignMagnitude, 69),
        Ok(-5)
    );
    assert_eq!(
        decode_relative_raw(RelativeEncoding::SignMagnitude, 127),
        Ok(-63)
    );
}

#[test]
fn relative_step_applies_acceleration_and_clamping() {
    let cfg = RelativeEncoderConfig {
        encoding: RelativeEncoding::TwosComplement,
        base_step: 0.01,
        accel_gain: 0.5,
        max_delta_per_event: 4,
    };
    let (v1, d1) = match apply_relative_step(0.5, 1, &cfg) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert_eq!(d1, 1);
    assert!((v1 - 0.51).abs() < 1e-9);

    let (v2, d2) = match apply_relative_step(0.5, 10, &cfg) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert_eq!(d2, 4);
    assert!((v2 - 0.60).abs() < 1e-9);

    let (v3, d3) = match apply_relative_step(0.02, 124, &cfg) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert_eq!(d3, -4);
    assert_eq!(v3, 0.0);
}

#[test]
fn pickup_mode_waits_until_crossing_then_latches() {
    let cfg = PickupConfig {
        mode: PickupMode::Pickup,
        tolerance: 0.02,
        resolution_14bit: false,
    };
    let mut state = PickupState::new(0.5);

    let r1 = match evaluate_pickup(&mut state, 0.5, 0.1, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(!r1.is_latched);
    assert!(!r1.moved);
    assert_eq!(r1.applied_value, 0.5);

    let r2 = match evaluate_pickup(&mut state, 0.5, 0.4, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(!r2.is_latched);
    assert!(!r2.moved);
    assert_eq!(r2.applied_value, 0.5);

    let r3 = match evaluate_pickup(&mut state, 0.5, 0.6, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(r3.is_latched);
    assert!(r3.crossed_target);
    assert!(r3.moved);
    assert_eq!(r3.applied_value, 0.6);

    let r4 = match evaluate_pickup(&mut state, 0.6, 0.85, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(r4.is_latched);
    assert_eq!(r4.applied_value, 0.85);
}

#[test]
fn pickup_mode_breaks_latch_when_target_jumps_externally() {
    let cfg = PickupConfig {
        mode: PickupMode::Pickup,
        tolerance: 0.015,
        resolution_14bit: false,
    };
    let mut state = PickupState::new(0.5);
    assert!(evaluate_pickup(&mut state, 0.5, 0.5, &cfg).is_ok());
    assert!(state.is_latched);

    let r = match evaluate_pickup(&mut state, 0.9, 0.52, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(!r.is_latched);
    assert_eq!(r.applied_value, 0.9);
}

#[test]
fn jump_mode_always_tracks_hardware_immediately() {
    let cfg = PickupConfig {
        mode: PickupMode::Jump,
        tolerance: 0.02,
        resolution_14bit: false,
    };
    let mut state = PickupState::new(0.2);
    let r = match evaluate_pickup(&mut state, 0.2, 0.8, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(r.is_latched);
    assert!(r.moved);
    assert_eq!(r.applied_value, 0.8);
}

#[test]
fn scale_mode_catches_smoothly_toward_upper_bound() {
    let cfg = PickupConfig {
        mode: PickupMode::Scale,
        tolerance: 0.01,
        resolution_14bit: false,
    };
    let mut state = PickupState::new(0.6);
    let r1 = match evaluate_pickup(&mut state, 0.6, 0.2, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(!r1.is_latched);
    assert_eq!(r1.applied_value, 0.6);

    let r2 = match evaluate_pickup(&mut state, 0.6, 0.4, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "unexpected error: {err}");
            return;
        }
    };
    assert!(!r2.is_latched);
    assert!(r2.moved);
    assert!((r2.applied_value - 0.7).abs() < 1e-9);
}

#[test]
fn registry_learn_capture_timeout_and_routing() {
    let mut reg = MidiLearnRegistry::new();
    let blocked = match MidiCcKey::new(0, 64) {
        Ok(k) => k,
        Err(_) => return,
    };
    let target_cc = match MidiCcKey::new(1, 21) {
        Ok(k) => k,
        Err(_) => return,
    };
    reg.block_cc(blocked);

    assert!(
        reg.arm_learn("mixer.track1.gain".to_owned(), 1000, 5000)
            .is_ok()
    );
    assert_eq!(
        reg.process_learn_cc(blocked, 1500),
        Err(MidiLearnSpecError::BlockedCc(blocked))
    );
    assert_eq!(
        reg.process_learn_cc(target_cc, 2000),
        Ok(Some(("mixer.track1.gain".to_owned(), target_cc)))
    );

    let entry = match MidiMappingEntry::new(
        "mixer.track1.gain".to_owned(),
        target_cc,
        MidiLearnMode::Relative(RelativeEncoderConfig::default()),
        0.0,
        1.0,
        false,
        0.5,
    ) {
        Ok(e) => e,
        Err(_) => return,
    };
    assert!(reg.register_mapping(entry).is_ok());

    let routed = match reg.process_cc_event(target_cc, 1, 0.5) {
        Ok(Some(res)) => res,
        _ => {
            assert!(false, "expected routed relative update");
            return;
        }
    };
    assert_eq!(routed.0, "mixer.track1.gain");
    assert!(routed.1.is_latched);
    assert!(routed.1.applied_value > 0.5);

    let summary = reg.snapshot_summary();
    assert_eq!(summary.mapping_count, 1);
    assert_eq!(summary.latched_count, 1);
    assert_eq!(summary.blocked_cc_count, 1);
    assert!(!summary.learn_active);
    assert!(summary.mapped_params.contains("mixer.track1.gain"));

    assert!(
        reg.arm_learn("synth.cutoff".to_owned(), 10_000, 2000)
            .is_ok()
    );
    assert!(reg.check_timeout(12_000));
    assert_eq!(reg.session(), &LearnSessionState::Idle);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MidiLearnSpecError::InvalidChannel(16);
    let msg = err.to_string();
    assert!(msg.contains("MIDI 通道"));
    assert!(msg.contains("无效"));

    let blocked_key = MidiCcKey {
        channel: 0,
        cc_number: 64,
    };
    let err2 = MidiLearnSpecError::BlockedCc(blocked_key);
    assert!(err2.to_string().contains("屏蔽"));
}
