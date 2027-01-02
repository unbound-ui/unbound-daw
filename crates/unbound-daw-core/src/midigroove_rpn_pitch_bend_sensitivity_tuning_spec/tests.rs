use super::{
    CoarseTuning, ControlChangeMessage, FineTuning, PitchBendSensitivity, RpnAddress, RpnError,
    RpnEvent, RpnParameterKind, RpnPolicy, RpnStateMachine, encode_coarse_tuning,
    encode_fine_tuning, encode_pitch_bend_sensitivity, encode_rpn_null_tail,
};

fn assert_approx(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "actual={actual}, expected={expected}, tolerance={tolerance}"
    );
}

#[test]
fn address_codes_and_null_detection() {
    let pbs = RpnAddress::pitch_bend_sensitivity();
    assert_eq!(pbs.pair_code(), 0x0000);
    assert_eq!(pbs.packed_14bit(), 0);
    assert_eq!(pbs.kind(), RpnParameterKind::PitchBendSensitivity);
    assert!(!pbs.is_null());

    let fine = RpnAddress::channel_fine_tuning();
    assert_eq!(fine.pair_code(), 0x0001);
    assert_eq!(fine.packed_14bit(), 1);
    assert_eq!(fine.kind(), RpnParameterKind::ChannelFineTuning);

    let coarse = RpnAddress::channel_coarse_tuning();
    assert_eq!(coarse.pair_code(), 0x0002);
    assert_eq!(coarse.packed_14bit(), 2);
    assert_eq!(coarse.kind(), RpnParameterKind::ChannelCoarseTuning);

    let null_addr = RpnAddress::null();
    assert_eq!(null_addr.pair_code(), 0x7F7F);
    assert_eq!(null_addr.packed_14bit(), 16_383);
    assert!(null_addr.is_null());
    assert_eq!(null_addr.kind(), RpnParameterKind::Null);

    assert!(matches!(
        RpnAddress::new(128, 0),
        Err(RpnError::InvalidRpnPair { msb: 128, lsb: 0 })
    ));
}

#[test]
fn default_channel_state_and_pitch_bend_math() {
    let machine = RpnStateMachine::default();
    let ch = match machine.channel_state(0) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch.pitch_bend_sensitivity(), PitchBendSensitivity::default());
    assert_eq!(ch.fine_tuning(), FineTuning::default());
    assert_eq!(ch.coarse_tuning(), CoarseTuning::default());
    assert!(ch.is_null_selected());
    assert_approx(ch.total_tuning_cents(), 0.0, 1e-9);

    let sens = ch.pitch_bend_sensitivity();
    assert_approx(sens.range_semitones(), 2.0, 1e-9);
    assert_approx(
        sens.pitch_bend_offset_semitones(8_192).unwrap_or(99.0),
        0.0,
        1e-9,
    );
    assert_approx(
        sens.pitch_bend_offset_semitones(0).unwrap_or(99.0),
        -2.0,
        1e-9,
    );
    assert_approx(
        sens.pitch_bend_offset_semitones(16_383).unwrap_or(99.0),
        2.0,
        1e-9,
    );
    assert_approx(
        sens.pitch_bend_offset_cents(4_096).unwrap_or(99.0),
        -100.0,
        1e-9,
    );
}

#[test]
fn pitch_bend_sensitivity_decode_with_cents_and_null_protection() {
    let mut machine = RpnStateMachine::default();
    let sens = match PitchBendSensitivity::new(12, 50) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let msgs = match encode_pitch_bend_sensitivity(2, sens, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let events = match machine.apply_cc_batch(&msgs) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(events.len(), 6);
    assert!(matches!(
        events[5],
        RpnEvent::ParameterClearedNull { channel: 2 }
    ));

    let ignored = match machine.apply_cc(2, 6, 24) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(matches!(
        ignored,
        RpnEvent::IgnoredNoActiveRpn {
            channel: 2,
            controller: 6,
            value: 24
        }
    ));

    let ch2 = match machine.channel_state(2) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch2.pitch_bend_sensitivity(), sens);
    assert_approx(ch2.pitch_bend_sensitivity().range_semitones(), 12.5, 1e-9);

    let offset = match machine.apply_pitch_bend(2, 16_383) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_approx(offset, 12.5, 1e-9);
}

#[test]
fn fine_and_coarse_tuning_14bit_and_combined_offset() {
    let mut machine = RpnStateMachine::default();
    let fine = match FineTuning::from_14bit(12_288) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let coarse = match CoarseTuning::from_msb(67) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    let fine_msgs = match encode_fine_tuning(5, fine, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let coarse_msgs = match encode_coarse_tuning(5, coarse, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(machine.apply_cc_batch(&fine_msgs).is_ok());
    assert!(machine.apply_cc_batch(&coarse_msgs).is_ok());

    let ch5 = match machine.channel_state(5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch5.coarse_tuning().offset_semitones(), 3);
    assert_approx(ch5.fine_tuning().offset_cents(), 50.006_104, 1e-3);
    assert_approx(ch5.total_tuning_cents(), 350.006_104, 1e-3);

    let combined = match ch5.total_pitch_offset_semitones(0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_approx(combined, 1.500_061, 1e-3);

    let ch0 = match machine.channel_state(0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch0.coarse_tuning().offset_semitones(), 0);
    assert_approx(ch0.fine_tuning().offset_cents(), 0.0, 1e-9);
}

#[test]
fn data_increment_and_decrement_clamp_properly() {
    let mut machine = RpnStateMachine::default();
    assert!(machine.apply_cc(1, 101, 0).is_ok());
    assert!(machine.apply_cc(1, 100, 0).is_ok());

    assert!(matches!(
        machine.apply_cc(1, 96, 0),
        Ok(RpnEvent::PitchBendSensitivityUpdated {
            channel: 1,
            sensitivity: PitchBendSensitivity {
                semitones: 3,
                cents: 0
            }
        })
    ));
    assert!(matches!(
        machine.apply_cc(1, 97, 10),
        Ok(RpnEvent::PitchBendSensitivityUpdated {
            channel: 1,
            sensitivity: PitchBendSensitivity {
                semitones: 0,
                cents: 0
            }
        })
    ));

    assert!(machine.apply_cc(1, 100, 1).is_ok());
    assert!(matches!(
        machine.apply_cc(1, 96, 5),
        Ok(RpnEvent::FineTuningUpdated { channel: 1, .. })
    ));
    let fine_val = machine
        .channel_state(1)
        .map(|s| s.fine_tuning().value_14bit())
        .unwrap_or(0);
    assert_eq!(fine_val, 8_197);

    assert!(machine.apply_cc(1, 100, 2).is_ok());
    assert!(matches!(
        machine.apply_cc(1, 96, 100),
        Ok(RpnEvent::CoarseTuningUpdated { channel: 1, .. })
    ));
    let coarse_msb = machine
        .channel_state(1)
        .map(|s| s.coarse_tuning().msb())
        .unwrap_or(0);
    assert_eq!(coarse_msb, 127);
}

#[test]
fn nrpn_selection_clears_active_rpn_and_blocks_data_entry() {
    let mut machine = RpnStateMachine::default();
    assert!(machine.apply_cc(3, 101, 0).is_ok());
    assert!(machine.apply_cc(3, 100, 2).is_ok());
    assert!(matches!(
        machine.apply_cc(3, 99, 1),
        Ok(RpnEvent::NrpnSelectedClearedRpn { channel: 3 })
    ));

    let blocked = machine.apply_cc(3, 6, 80);
    assert!(matches!(
        blocked,
        Ok(RpnEvent::IgnoredNrpnActive {
            channel: 3,
            controller: 6,
            value: 80
        })
    ));
    let ch3 = match machine.channel_state(3) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(ch3.is_nrpn_active());
    assert_eq!(ch3.coarse_tuning().offset_semitones(), 0);
}

#[test]
fn unknown_rpn_is_tracked_without_corrupting_standard_parameters() {
    let mut machine = RpnStateMachine::default();
    assert!(machine.apply_cc(4, 101, 0).is_ok());
    assert!(machine.apply_cc(4, 100, 5).is_ok());
    let evt_msb = machine.apply_cc(4, 6, 42);
    let evt_lsb = machine.apply_cc(4, 38, 17);
    assert!(matches!(
        evt_msb,
        Ok(RpnEvent::IgnoredUnknownRpn { channel: 4, .. })
    ));
    assert!(matches!(
        evt_lsb,
        Ok(RpnEvent::IgnoredUnknownRpn { channel: 4, .. })
    ));

    let ch4 = match machine.channel_state(4) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let addr = match RpnAddress::new(0, 5) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch4.unknown_rpn_pair(addr), Some((Some(42), Some(17))));
    assert_eq!(
        ch4.pitch_bend_sensitivity(),
        PitchBendSensitivity::default()
    );
    assert_eq!(ch4.fine_tuning(), FineTuning::default());
    assert_eq!(ch4.coarse_tuning(), CoarseTuning::default());
}

#[test]
fn policy_auto_null_and_preserve_fine_lsb() {
    let policy = RpnPolicy {
        reset_fine_lsb_on_msb: false,
        auto_null_on_single_data_write: true,
        treat_zero_inc_dec_as_one: true,
    };
    let mut machine = RpnStateMachine::new(policy);
    assert!(machine.apply_cc(6, 101, 0).is_ok());
    assert!(machine.apply_cc(6, 100, 1).is_ok());
    assert!(machine.apply_cc(6, 38, 33).is_ok());
    let ch6_after_lsb = match machine.channel_state(6) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(ch6_after_lsb.is_null_selected());
    assert_eq!(ch6_after_lsb.fine_tuning().lsb(), 33);

    assert!(machine.apply_cc(6, 101, 0).is_ok());
    assert!(machine.apply_cc(6, 100, 1).is_ok());
    assert!(machine.apply_cc(6, 6, 70).is_ok());
    let ch6_after_msb = match machine.channel_state(6) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch6_after_msb.fine_tuning().msb(), 70);
    assert_eq!(ch6_after_msb.fine_tuning().lsb(), 33);
}

#[test]
fn validation_errors_are_simplified_chinese_and_accurate() {
    let err_ch = ControlChangeMessage::new(16, 6, 0).err();
    assert!(matches!(err_ch, Some(RpnError::InvalidChannel(16))));
    if let Some(e) = err_ch {
        assert!(e.to_string().contains("非法的通道编号"));
    }

    let err_cc = ControlChangeMessage::new(0, 128, 0).err();
    assert!(matches!(err_cc, Some(RpnError::InvalidController(128))));
    if let Some(e) = err_cc {
        assert!(e.to_string().contains("非法的控制器编号"));
    }

    let err_val = ControlChangeMessage::new(0, 6, 128).err();
    assert!(matches!(err_val, Some(RpnError::InvalidDataValue(128))));
    if let Some(e) = err_val {
        assert!(e.to_string().contains("非法的数据字节"));
    }

    let err_pb = PitchBendSensitivity::default()
        .pitch_bend_offset_semitones(16_384)
        .err();
    assert!(matches!(
        err_pb,
        Some(RpnError::InvalidPitchBendValue(16_384))
    ));
    if let Some(e) = err_pb {
        assert!(e.to_string().contains("弯音轮"));
    }

    let err_fine = FineTuning::from_14bit(16_384).err();
    assert!(matches!(
        err_fine,
        Some(RpnError::InvalidFourteenBitValue(16_384))
    ));
    if let Some(e) = err_fine {
        assert!(e.to_string().contains("14 位参数值"));
    }
}

#[test]
fn finish_with_null_and_channel_reset_isolation() {
    let mut machine = RpnStateMachine::default();
    assert!(machine.apply_cc(0, 101, 0).is_ok());
    assert!(machine.apply_cc(0, 100, 0).is_ok());
    assert!(machine.apply_cc(0, 6, 24).is_ok());

    assert!(machine.apply_cc(15, 101, 0).is_ok());
    assert!(machine.apply_cc(15, 100, 2).is_ok());
    assert!(machine.apply_cc(15, 6, 52).is_ok());

    let tail = match machine.finish_channel_with_null(0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tail.len(), 2);
    assert!(matches!(
        tail[1],
        RpnEvent::ParameterClearedNull { channel: 0 }
    ));

    let null_msgs = match encode_rpn_null_tail(15) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(null_msgs.len(), 2);
    assert!(machine.apply_cc_batch(&null_msgs).is_ok());

    assert!(machine.reset_channel(0).is_ok());
    assert_eq!(machine.active_channels().len(), 1);
    assert!(machine.active_channels().contains(&15));

    let ch0 = match machine.channel_state_snapshot(0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch0.pitch_bend_sensitivity().semitones, 2);

    let ch15 = match machine.channel_state(15) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(ch15.coarse_tuning().offset_semitones(), -12);
}
