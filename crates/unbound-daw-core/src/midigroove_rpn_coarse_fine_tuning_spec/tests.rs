use super::*;

#[test]
fn rpn_address_validation_and_targets() {
    let fine = RpnAddress::fine_tuning();
    assert_eq!(fine.msb(), 0);
    assert_eq!(fine.lsb(), 1);
    assert!(!fine.is_null());
    assert_eq!(fine.target(), Ok(Some(RpnTuningTarget::FineTuning)));

    let coarse = RpnAddress::coarse_tuning();
    assert_eq!(coarse.msb(), 0);
    assert_eq!(coarse.lsb(), 2);
    assert_eq!(coarse.target(), Ok(Some(RpnTuningTarget::CoarseTuning)));

    let null_addr = RpnAddress::null();
    assert!(null_addr.is_null());
    assert_eq!(null_addr.target(), Ok(None));

    let unsupported = RpnAddress::new(0, 0);
    assert!(unsupported.is_ok());
    if let Ok(addr) = unsupported {
        let err = addr.target();
        assert_eq!(
            err,
            Err(RpnTuningError::UnsupportedRpnAddress { msb: 0, lsb: 0 })
        );
        if let Err(e) = err {
            assert!(e.to_string().contains("不支持的 RPN 调音地址"));
        }
    }

    let bad = RpnAddress::new(128, 0);
    assert!(bad.is_err());
    if let Err(e) = bad {
        assert!(e.to_string().contains("越界"));
    }
}

#[test]
fn data_entry_14bit_boundaries() {
    let center = RpnDataEntry14Bit::zero_center();
    assert_eq!(center.msb(), 64);
    assert_eq!(center.lsb(), 0);
    assert_eq!(center.to_u14(), 8192);
    assert!(center.is_zero_center());
    assert!(center.has_zero_lsb());

    let max = RpnDataEntry14Bit::from_u14(16383);
    assert_eq!(
        max.map(|v| (v.msb(), v.lsb(), v.to_u14())),
        Ok((127, 127, 16383))
    );

    let min = RpnDataEntry14Bit::from_u14(0);
    assert_eq!(min.map(|v| (v.msb(), v.lsb(), v.to_u14())), Ok((0, 0, 0)));

    let overflow = RpnDataEntry14Bit::from_u14(16384);
    assert_eq!(
        overflow,
        Err(RpnTuningError::InvalidData14Bit { value: 16384 })
    );
}

#[test]
fn coarse_tuning_conversions_and_bounds() {
    let zero = CoarseTuningValue::zero();
    assert_eq!(zero.semitones(), 0);
    assert_eq!(zero.raw_msb(), 64);
    assert_eq!(zero.raw_lsb(), 0);
    assert!(zero.is_zero_position());
    assert!((zero.total_cents() - 0.0).abs() < 1e-9);

    let low = CoarseTuningValue::from_semitones(-64);
    assert_eq!(low.as_ref().map(|v| v.raw_msb()), Ok(0));
    assert_eq!(low.as_ref().map(|v| v.semitones()), Ok(-64));

    let high = CoarseTuningValue::from_semitones(63);
    assert_eq!(high.as_ref().map(|v| v.raw_msb()), Ok(127));
    assert_eq!(high.as_ref().map(|v| v.semitones()), Ok(63));

    assert!(CoarseTuningValue::from_semitones(-65).is_err());
    assert!(CoarseTuningValue::from_semitones(64).is_err());
}

#[test]
fn fine_tuning_conversions_and_bounds() {
    let zero = FineTuningValue::zero();
    assert!(zero.is_zero_position());
    assert_eq!(zero.raw(), 8192);
    assert!((zero.cents() - 0.0).abs() < 1e-9);

    let plus_50 = FineTuningValue::from_cents_rounded(50.0);
    assert!(plus_50.is_ok());
    if let Ok(v) = plus_50 {
        assert_eq!(v.raw(), 12288);
        assert!((v.cents() - 50.0).abs() < 1e-9);
        assert!((v.semitones() - 0.5).abs() < 1e-9);
    }

    let minus_100 = FineTuningValue::from_cents_rounded(-100.0);
    assert_eq!(minus_100.map(|v| v.raw()), Ok(0));

    let plus_100 = FineTuningValue::from_cents_rounded(100.0);
    assert_eq!(plus_100.map(|v| v.raw()), Ok(16383));

    assert!(FineTuningValue::from_cents_rounded(100.5).is_err());
    assert!(FineTuningValue::from_cents_rounded(f64::NAN).is_err());
    assert!(FineTuningValue::from_u14(20000).is_err());
}

#[test]
fn composite_tuning_roundtrip_and_zero_reset_validation() {
    let coarse = match CoarseTuningValue::from_semitones(2) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let fine = match FineTuningValue::from_cents_rounded(-25.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let composite = CompositeRpnTuning::new(coarse, fine);
    assert!(!composite.is_zero_position());
    assert!((composite.total_cents() - 175.0).abs() < 1e-9);
    assert!((composite.total_semitones() - 1.75).abs() < 1e-9);

    let events = match composite.to_cc_events(3, 960) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(events.len(), 10);

    let mut validator = RpnTuningSequenceValidator::strict();
    for event in events {
        assert_eq!(validator.apply(event), Ok(()));
    }
    let report = validator.finalize();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.event_count(), 10);
        assert!(r.all_channels_closed());
        assert_eq!(r.final_tunings().get(&3), Some(&composite));
        assert!(r.zero_reset_channels().is_empty());
    }

    let zero_events = match CompositeRpnTuning::zero().to_cc_events(3, 1920) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    for event in zero_events {
        assert_eq!(validator.apply(event), Ok(()));
    }
    assert_eq!(validator.validate_channel_zero_reset(3), Ok(()));
    let zero_report = validator.finalize();
    assert!(zero_report.is_ok());
    if let Ok(r) = zero_report {
        assert!(r.zero_reset_channels().contains(&3));
    }
}

#[test]
fn validator_rejects_protocol_violations_in_chinese() {
    let mut validator = RpnTuningSequenceValidator::strict();

    let orphan = match RpnCcEvent::new(0, 6, 64, 0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let err = validator.apply(orphan);
    assert_eq!(
        err,
        Err(RpnTuningError::OrphanDataEntry {
            channel: 0,
            controller: 6,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("孤立数据输入"));
    }

    let ev1 = RpnCcEvent::new(1, 101, 0, 10);
    let ev2 = RpnCcEvent::new(1, 100, 2, 10);
    let ev3 = RpnCcEvent::new(1, 38, 1, 10);
    if let (Ok(e1), Ok(e2), Ok(e3)) = (ev1, ev2, ev3) {
        assert_eq!(validator.apply(e1), Ok(()));
        assert_eq!(validator.apply(e2), Ok(()));
        let lsb_err = validator.apply(e3);
        assert_eq!(
            lsb_err,
            Err(RpnTuningError::CoarseNonZeroLsb { channel: 1, lsb: 1 })
        );
        if let Err(e) = lsb_err {
            assert!(e.to_string().contains("粗调 RPN 0/2"));
        }
    }

    let unclosed = validator.finalize();
    assert_eq!(
        unclosed,
        Err(RpnTuningError::UnclosedRpnSelection {
            channel: 1,
            msb: 0,
            lsb: 2,
        })
    );
    if let Err(e) = unclosed {
        assert!(e.to_string().contains("未关闭 RPN"));
    }
}

#[test]
fn validator_rejects_non_monotonic_tick_and_tracks_multi_channel() {
    let mut validator = RpnTuningSequenceValidator::strict();
    let ch0 = match CompositeRpnTuning::zero().to_cc_events(0, 480) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ch2 = match CompositeRpnTuning::zero().to_cc_events(2, 960) {
        Ok(v) => v,
        Err(_) => return,
    };
    for ev in ch0 {
        assert_eq!(validator.apply(ev), Ok(()));
    }
    for ev in ch2 {
        assert_eq!(validator.apply(ev), Ok(()));
    }
    if let Ok(backward) = RpnCcEvent::new(0, 101, 127, 100) {
        let err = validator.apply(backward);
        assert_eq!(
            err,
            Err(RpnTuningError::NonMonotonicTick {
                channel: 0,
                previous_tick: 480,
                current_tick: 100,
            })
        );
    }
    if let Ok(report) = validator.finalize() {
        assert_eq!(report.channels_seen().len(), 2);
        assert_eq!(report.zero_reset_channels().len(), 2);
    }
}

#[test]
fn validator_detects_incomplete_zero_reset_and_bad_inputs() {
    let mut validator = RpnTuningSequenceValidator::strict();
    assert_eq!(
        RpnCcEvent::new(16, 101, 0, 0),
        Err(RpnTuningError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        RpnCcEvent::new(0, 7, 100, 0),
        Err(RpnTuningError::InvalidController { controller: 7 })
    );
    assert_eq!(
        RpnCcEvent::new(0, 6, 128, 0),
        Err(RpnTuningError::InvalidDataByte {
            field: "CC 数值",
            value: 128,
        })
    );

    let err = validator.validate_channel_zero_reset(5);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("零位复位校验失败"));
    }

    if let (Ok(e1), Ok(e2), Ok(e3), Ok(e4), Ok(e5)) = (
        RpnCcEvent::new(4, 101, 0, 0),
        RpnCcEvent::new(4, 100, 2, 0),
        RpnCcEvent::new(4, 6, 64, 0),
        RpnCcEvent::new(4, 101, 127, 0),
        RpnCcEvent::new(4, 100, 127, 0),
    ) {
        assert_eq!(validator.apply(e1), Ok(()));
        assert_eq!(validator.apply(e2), Ok(()));
        assert_eq!(validator.apply(e3), Ok(()));
        assert_eq!(validator.apply(e4), Ok(()));
        assert_eq!(validator.apply(e5), Ok(()));
        let incomplete = validator.validate_channel_zero_reset(4);
        assert!(incomplete.is_err());
        if let Err(e) = incomplete {
            assert!(e.to_string().contains("未完整写入 MSB 与 LSB"));
        }
    }
}
