use super::{
    FaderBankPolicy, FaderChannel, FaderChannelSnapshot, FaderTouchEvent, McuFaderBankState,
    McuFaderError, McuFaderMessage, PitchBend14, TouchFeedbackDecision, TouchState, db_to_raw,
    is_near_unity_0db, millidb_to_raw, raw_to_db, raw_to_millidb, snap_to_unity_0db,
    standard_anchors, validate_snapshot_uniqueness,
};

#[test]
fn pitch_bend_14bit_roundtrip_all_channels() {
    for idx in 0..=8u8 {
        let ch = FaderChannel::new(idx).or_else(|e| Err(e)).ok();
        assert!(ch.is_some());
        let Some(ch) = ch else { continue };
        assert_eq!(ch.pitch_bend_status(), 0xE0 + idx);
        assert_eq!(ch.is_master(), idx == 8);
        assert_eq!(ch.touch_note(), 0x68 + idx);

        let value = PitchBend14::unity_0db();
        let msg = McuFaderMessage { channel: ch, value };
        let encoded = msg.encode();
        assert_eq!(encoded, [0xE0 + idx, 0x00, 0x60]);
        let decoded = McuFaderMessage::decode(&encoded);
        assert_eq!(decoded, Ok(msg));
    }
    assert_eq!(
        FaderChannel::new(9),
        Err(McuFaderError::InvalidFaderIndex(9))
    );
    assert_eq!(
        FaderChannel::from_pitch_bend_status(0xE9),
        Err(McuFaderError::InvalidFaderIndex(9))
    );
    assert_eq!(
        FaderChannel::from_pitch_bend_status(0xB0),
        Err(McuFaderError::InvalidStatusByte(0xB0))
    );
    assert_eq!(
        PitchBend14::from_lsb_msb(0x80, 0x00),
        Err(McuFaderError::InvalidMidiDataByte {
            label: "LSB",
            value: 0x80
        })
    );
    assert_eq!(
        PitchBend14::new(16384),
        Err(McuFaderError::InvalidRawValue(16384))
    );
}

#[test]
fn unity_0db_anchor_and_monotonic_taper() {
    let anchors = standard_anchors();
    assert!(anchors.len() >= 8);
    let mut prev_raw = 0u16;
    let mut prev_db: Option<i32> = None;
    for (i, anchor) in anchors.iter().enumerate() {
        if i > 0 {
            assert!(anchor.raw > prev_raw);
            if let (Some(p), Some(cur)) = (prev_db, anchor.millidb) {
                assert!(cur > p);
            }
        }
        prev_raw = anchor.raw;
        prev_db = anchor.millidb;
    }

    let unity = PitchBend14::unity_0db();
    assert_eq!(unity.raw(), 12288);
    assert_eq!(raw_to_millidb(unity), Some(0));
    assert_eq!(millidb_to_raw(Some(0)), Ok(unity));
    assert_eq!(raw_to_millidb(PitchBend14::minimum()), None);
    assert_eq!(millidb_to_raw(None), Ok(PitchBend14::minimum()));
    assert!(raw_to_db(PitchBend14::minimum()).is_infinite());
    assert_eq!(db_to_raw(f64::NEG_INFINITY), Ok(PitchBend14::minimum()));
    assert_eq!(db_to_raw(f64::NAN), Err(McuFaderError::NonFiniteDb));
    assert_eq!(db_to_raw(0.0), Ok(unity));

    let max = PitchBend14::maximum();
    assert_eq!(raw_to_millidb(max), Some(10_000));
    assert_eq!(millidb_to_raw(Some(10_000)), Ok(max));

    let slightly_off = PitchBend14::new(12288 + 20);
    assert!(slightly_off.is_ok());
    if let Ok(val) = slightly_off {
        assert_eq!(is_near_unity_0db(val, 48), Ok(true));
        assert_eq!(snap_to_unity_0db(val, 48), Ok(unity));
        assert_eq!(is_near_unity_0db(val, 10), Ok(false));
        assert_eq!(snap_to_unity_0db(val, 10), Ok(val));
    }
}

#[test]
fn touch_note_codec_and_validation() {
    let ch = match FaderChannel::new(0) {
        Ok(c) => c,
        Err(_) => return,
    };
    let pressed = FaderTouchEvent::pressed(ch, 100);
    let raw_on = pressed.encode_note_on();
    assert_eq!(raw_on, [0x90, 0x68, 0x7F]);
    let decoded_on = FaderTouchEvent::decode_midi(&raw_on, 100);
    assert_eq!(decoded_on, Ok(pressed));

    let master = match FaderChannel::new(8) {
        Ok(c) => c,
        Err(_) => return,
    };
    let rel_note_off = FaderTouchEvent::released(master, 200).encode_note_off();
    assert_eq!(rel_note_off, [0x80, 0x70, 0x00]);
    let decoded_off = FaderTouchEvent::decode_midi(&rel_note_off, 200);
    assert_eq!(decoded_off, Ok(FaderTouchEvent::released(master, 200)));

    let rel_zero_vel = [0x90, 0x70, 0x00];
    assert_eq!(
        FaderTouchEvent::decode_midi(&rel_zero_vel, 300),
        Ok(FaderTouchEvent::released(master, 300))
    );

    assert_eq!(
        FaderTouchEvent::decode_midi(&[0x91, 0x68, 0x7F], 10),
        Err(McuFaderError::InvalidTouchChannel(1))
    );
    assert_eq!(
        FaderTouchEvent::decode_midi(&[0x90, 0x67, 0x7F], 10),
        Err(McuFaderError::InvalidTouchNote(0x67))
    );
    assert_eq!(
        FaderTouchEvent::decode_midi(&[0x90, 0x71, 0x7F], 10),
        Err(McuFaderError::InvalidTouchNote(0x71))
    );
    assert_eq!(
        FaderTouchEvent::decode_midi(&[0x90, 0x68], 10),
        Err(McuFaderError::InvalidMessageLength {
            expected: 3,
            actual: 2
        })
    );
}

#[test]
fn bank_state_touch_suppresses_and_releases_pending_automation() {
    let policy = FaderBankPolicy::default_policy();
    let bank_res = McuFaderBankState::new(policy);
    assert!(bank_res.is_ok());
    let mut bank = match bank_res {
        Ok(b) => b,
        Err(_) => return,
    };
    let ch = match FaderChannel::new(2) {
        Ok(c) => c,
        Err(_) => return,
    };
    let target = match PitchBend14::new(9000) {
        Ok(v) => v,
        Err(_) => return,
    };
    let near_unity = match PitchBend14::new(12296) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(
        bank.plan_automation_feedback(ch, near_unity, 10),
        Ok(TouchFeedbackDecision::SkipWithinDeadzone {
            channel: ch,
            current: PitchBend14::unity_0db(),
            target: near_unity
        })
    );

    assert_eq!(bank.apply_touch(FaderTouchEvent::pressed(ch, 20)), Ok(None));
    assert!(bank.touched_channels().contains(&2));
    assert_eq!(
        bank.plan_automation_feedback(ch, target, 30),
        Ok(TouchFeedbackDecision::SuppressWhileTouched {
            channel: ch,
            deferred_target: target
        })
    );
    assert_eq!(
        bank.snapshot(ch).map(|s| s.touch),
        Some(TouchState::Touched)
    );
    assert_eq!(bank.snapshot(ch).map(|s| s.suppressed_count), Some(1));

    assert_eq!(
        bank.apply_touch(FaderTouchEvent::released(ch, 40)),
        Ok(Some(target))
    );
    assert!(!bank.touched_channels().contains(&2));
    assert_eq!(
        bank.plan_automation_feedback(ch, target, 50),
        Ok(TouchFeedbackDecision::SendToMotor {
            channel: ch,
            target
        })
    );
    assert_eq!(bank.snapshot(ch).map(|s| s.motor_update_count), Some(1));
    assert_eq!(
        bank.apply_hardware_fader(
            McuFaderMessage {
                channel: ch,
                value: near_unity
            },
            60
        ),
        Ok(PitchBend14::unity_0db())
    );
    assert_eq!(
        bank.apply_touch(FaderTouchEvent::released(ch, 55)),
        Err(McuFaderError::InvalidTimestampOrder {
            previous: 60,
            current: 55
        })
    );
}

#[test]
fn snapshot_uniqueness_and_chinese_error_messages() {
    let policy = FaderBankPolicy::default_policy();
    let bank = match McuFaderBankState::new(policy) {
        Ok(b) => b,
        Err(_) => return,
    };
    let all: Vec<FaderChannelSnapshot> = bank.all_snapshots();
    assert_eq!(all.len(), 9);
    assert_eq!(validate_snapshot_uniqueness(&all), Ok(()));

    let dup = vec![all[0], all[0]];
    assert_eq!(
        validate_snapshot_uniqueness(&dup),
        Err(McuFaderError::DuplicateFaderInSnapshot(0))
    );

    let msg = McuFaderError::InvalidFaderIndex(9).to_string();
    assert!(msg.contains("推子通道编号越界"));
    let msg2 = McuFaderError::InvalidTouchNote(0x60).to_string();
    assert!(msg2.contains("触摸感应音符编号越界"));
    let msg3 = McuFaderError::InvalidRawValue(20000).to_string();
    assert!(msg3.contains("弯音原始值越界"));
}
