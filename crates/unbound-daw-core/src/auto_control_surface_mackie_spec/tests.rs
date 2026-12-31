use super::*;

#[test]
fn fader_pitch_bend_roundtrip_all_slots() -> Result<(), MackieSpecError> {
    let sample_values = [0_u16, 1, 127, 128, 8192, 12_288, 16_382, 16_383];
    for idx in 0..=8 {
        let slot = FaderSlot::from_index(idx)?;
        for raw in sample_values {
            let msg = encode_fader_message(slot, raw)?;
            let (decoded_slot, decoded_raw) = decode_fader_message(&msg)?;
            assert_eq!(decoded_slot, slot);
            assert_eq!(decoded_raw, raw);
        }
    }
    assert!(FaderSlot::from_index(9).is_err());
    assert!(encode_fader_message(FaderSlot::Channel(8), 0).is_err());
    assert!(encode_fader_message(FaderSlot::Master, 16_384).is_err());
    assert!(decode_fader_message(&[0xE0, 0x00]).is_err());
    assert!(decode_fader_message(&[0x90, 0x00, 0x00]).is_err());
    assert!(pitch_bend_bytes_to_raw(0x80, 0x00).is_err());
    assert!(pitch_bend_bytes_to_raw(0x00, 0x80).is_err());
    Ok(())
}

#[test]
fn fader_calibration_roundtrip_within_one_lsb() -> Result<(), MackieSpecError> {
    let cal = FaderCalibrationCurve::default_mcu();
    cal.validate()?;
    let unity = cal.unity_norm()?;
    assert!(unity > 0.7 && unity < 0.8);

    let mut raw = cal.deadband_raw;
    while raw <= cal.raw_max - cal.deadband_raw {
        let norm = cal.raw_to_norm(raw)?;
        let roundtrip = cal.norm_to_raw(norm)?;
        let diff = raw.abs_diff(roundtrip);
        assert!(diff <= 1);
        raw += 64;
    }

    assert_eq!(cal.raw_to_norm(0)?, 0.0);
    assert_eq!(cal.raw_to_norm(cal.deadband_raw)?, 0.0);
    assert_eq!(cal.raw_to_norm(16_383)?, 1.0);
    assert_eq!(cal.norm_to_raw(-0.5)?, cal.deadband_raw);
    assert_eq!(cal.norm_to_raw(1.5)?, cal.raw_max - cal.deadband_raw);
    assert!(cal.norm_to_raw(f64::NAN).is_err());
    assert!(cal.norm_to_raw(f64::INFINITY).is_err());

    let bad = FaderCalibrationCurve {
        raw_min: 100,
        raw_unity_0db: 50,
        raw_max: 200,
        deadband_raw: 0,
        taper_exponent: 1.0,
    };
    assert!(bad.validate().is_err());
    Ok(())
}

#[test]
fn vpot_delta_and_led_ring_codec() -> Result<(), MackieSpecError> {
    for delta in [-63_i8, -12, -1, 1, 7, 63] {
        let vpot = VpotDelta { channel: 3, delta };
        let frame = vpot.encode_cc_message()?;
        let decoded = VpotDelta::decode_cc_message(&frame)?;
        assert_eq!(decoded, vpot);
    }
    assert!(VpotDelta::decode_cc_message(&[0xB0, 0x10, 0x00]).is_err());
    assert!(VpotDelta::decode_cc_message(&[0xB0, 0x10, 0x40]).is_err());
    assert!(VpotDelta::decode_cc_message(&[0xB0, 0x10, 0x81]).is_err());
    assert!(
        VpotDelta {
            channel: 8,
            delta: 1
        }
        .encode_cc_message()
        .is_err()
    );
    assert!(
        VpotDelta {
            channel: 0,
            delta: 0
        }
        .encode_cc_message()
        .is_err()
    );

    for mode in [
        VpotLedMode::Single,
        VpotLedMode::BoostCut,
        VpotLedMode::Wrap,
        VpotLedMode::Spread,
    ] {
        for level in [0_u8, 1, 6, 11] {
            let ring = VpotLedRing {
                mode,
                level,
                center_dot: level == 6,
            };
            let frame = ring.encode_cc_message(5)?;
            let (ch, decoded) = VpotLedRing::decode_cc_message(&frame)?;
            assert_eq!(ch, 5);
            assert_eq!(decoded, ring);
        }
    }
    let overflow_ring = VpotLedRing {
        mode: VpotLedMode::Single,
        level: 12,
        center_dot: false,
    };
    assert!(overflow_ring.encode_cc_message(0).is_err());
    assert!(VpotLedRing::decode_data_byte(0x80).is_err());
    assert!(VpotLedMode::from_code(9).is_none());
    Ok(())
}

#[test]
fn touch_led_transport_and_inbound_decoding() -> Result<(), MackieSpecError> {
    let touch_master_on = McuInboundEvent::decode_midi_message(&[0x90, 0x70, 0x7F])?;
    assert_eq!(
        touch_master_on,
        McuInboundEvent::Touch {
            slot: FaderSlot::Master,
            touched: true,
        }
    );
    let touch_ch2_off = McuInboundEvent::decode_midi_message(&[0x90, 0x6A, 0x00])?;
    assert_eq!(
        touch_ch2_off,
        McuInboundEvent::Touch {
            slot: FaderSlot::Channel(2),
            touched: false,
        }
    );

    let play_press = McuInboundEvent::decode_midi_message(&[0x90, 0x5E, 0x7F])?;
    assert_eq!(
        play_press,
        McuInboundEvent::Button {
            target: McuButtonTarget::Transport(TransportButton::Play),
            pressed: true,
        }
    );

    let mute_ch0 = McuLedFeedback {
        target: McuButtonTarget::ChannelLed {
            kind: ChannelLedKind::Mute,
            channel: 0,
        },
        state: LedState::Blink,
    };
    assert_eq!(mute_ch0.encode_note_on()?, [0x90, 0x10, 0x01]);
    assert_eq!(LedState::from_velocity(0x00)?, LedState::Off);
    assert_eq!(LedState::from_velocity(0x01)?, LedState::Blink);
    assert_eq!(LedState::from_velocity(0x7F)?, LedState::On);
    assert!(LedState::from_velocity(0x40).is_err());

    let fader_in = McuInboundEvent::decode_midi_message(&[0xE1, 0x00, 0x40])?;
    assert_eq!(
        fader_in,
        McuInboundEvent::Fader {
            slot: FaderSlot::Channel(1),
            raw: 8192,
        }
    );
    let vpot_in = McuInboundEvent::decode_midi_message(&[0xB0, 0x12, 0x43])?;
    assert_eq!(
        vpot_in,
        McuInboundEvent::Vpot(VpotDelta {
            channel: 2,
            delta: -3,
        })
    );
    assert!(McuInboundEvent::decode_midi_message(&[0xF0, 0x00, 0xF7]).is_err());
    Ok(())
}

#[test]
fn scribble_strip_sanitize_diff_and_apply() -> Result<(), MackieSpecError> {
    let mut prev = ScribbleStrip::blank();
    let mut next = ScribbleStrip::blank();
    next.set_channel_label(0, 0, "Kick\n\t12345")?;
    next.set_channel_label(1, 7, "MasterBus")?;

    let row0 = next.row_bytes(0)?;
    assert_eq!(&row0[0..7], b"Kick  1");
    let row1 = next.row_bytes(1)?;
    assert_eq!(&row1[49..56], b"MasterB");

    let frames = next.encode_diff_sysex(&prev);
    assert_eq!(frames.len(), 3);
    for frame in &frames {
        assert_eq!(&frame[..6], &SYSEX_HEADER);
        assert_eq!(frame[frame.len() - 1], SYSEX_END);
        prev.apply_sysex(frame)?;
    }
    assert_eq!(prev, next);
    assert!(next.encode_diff_sysex(&prev).is_empty());

    assert!(next.set_channel_label(2, 0, "X").is_err());
    assert!(next.set_channel_label(0, 8, "X").is_err());
    assert!(prev.apply_sysex(&[0xF0, 0x01, 0xF7]).is_err());
    assert!(
        prev.apply_sysex(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 112, b'A', 0xF7])
            .is_err()
    );
    assert!(
        prev.apply_sysex(&[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 111, b'A', b'B', 0xF7])
            .is_err()
    );
    Ok(())
}

#[test]
fn timecode_diff_messages() -> Result<(), MackieSpecError> {
    let prev = TimecodeDisplay::from_ascii_bytes(b"0010100000")?;
    let next = TimecodeDisplay::from_ascii_bytes(b"0010200500")?;
    let diffs = next.diff_cc_messages(&prev);
    assert_eq!(diffs.len(), 2);
    assert_eq!(diffs[0], [0xB0, 0x44, b'2']);
    assert_eq!(diffs[1], [0xB0, 0x47, b'5']);
    assert!(TimecodeDisplay::from_ascii_bytes(b"123").is_err());
    Ok(())
}

#[test]
fn tracker_echo_suppression_and_rate_limit() -> Result<(), MackieSpecError> {
    let policy = FeedbackPolicy::default_mcu();
    let cal = FaderCalibrationCurve::default_mcu();
    let mut tracker = McuSurfaceTracker::new(policy, cal)?;
    let ch0 = FaderSlot::Channel(0);

    tracker.on_inbound_event(
        McuInboundEvent::Touch {
            slot: ch0,
            touched: true,
        },
        100,
    )?;
    assert!(!tracker.can_send_fader(ch0, 100));
    assert!(tracker.queue_fader_feedback(ch0, 9000, 500)?.is_none());

    tracker.on_inbound_event(
        McuInboundEvent::Touch {
            slot: ch0,
            touched: false,
        },
        500,
    )?;
    assert!(!tracker.can_send_fader(ch0, 619));
    assert!(tracker.queue_fader_feedback(ch0, 9000, 619)?.is_none());

    let first_out = tracker.queue_fader_feedback(ch0, 9000, 620)?;
    assert_eq!(first_out, Some(encode_fader_message(ch0, 9000)?));
    assert!(tracker.queue_fader_feedback(ch0, 9100, 627)?.is_none());
    let second_out = tracker.queue_fader_feedback(ch0, 9100, 628)?;
    assert_eq!(second_out, Some(encode_fader_message(ch0, 9100)?));
    assert!(tracker.queue_fader_feedback(ch0, 9100, 700)?.is_none());

    let ring = VpotLedRing {
        mode: VpotLedMode::BoostCut,
        level: 6,
        center_dot: true,
    };
    assert!(tracker.queue_vpot_ring_feedback(0, ring)?.is_some());
    assert!(tracker.queue_vpot_ring_feedback(0, ring)?.is_none());

    let led = McuLedFeedback {
        target: McuButtonTarget::Transport(TransportButton::Play),
        state: LedState::On,
    };
    assert!(tracker.queue_led_feedback(led)?.is_some());
    assert!(tracker.queue_led_feedback(led)?.is_none());

    let mut lcd = ScribbleStrip::blank();
    lcd.set_channel_label(0, 0, "Vocal")?;
    let lcd_frames = tracker.queue_lcd_feedback(&lcd, 1000);
    assert_eq!(lcd_frames.len(), 1);
    lcd.set_channel_label(0, 1, "Bass")?;
    assert!(tracker.queue_lcd_feedback(&lcd, 1032).is_empty());
    assert_eq!(tracker.queue_lcd_feedback(&lcd, 1033).len(), 1);

    let norm_out = tracker.queue_fader_feedback_norm(FaderSlot::Master, 0.5, 1000)?;
    assert!(norm_out.is_some());
    let state = tracker.slot_state(ch0)?;
    assert!(!state.is_touched);
    assert_eq!(state.last_fader_raw, Some(9100));
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let err = MackieSpecError::FaderRawOutOfRange { raw: 20_000 };
    let msg = format!("{}", err);
    assert!(msg.contains("推子原始值超出"));
    let bad_policy = FeedbackPolicy {
        echo_suppression_ms: 120,
        fader_feedback_interval_ms: 0,
        lcd_feedback_interval_ms: 33,
    };
    assert!(bad_policy.validate().is_err());
    let err_policy = format!("{}", MackieSpecError::InvalidPolicy("测试"));
    assert!(err_policy.contains("控制面反馈策略无效"));
}
