use super::{
    ChannelRpnState, PbRpnError, PitchBend14Bit, PitchBendMappingMode, PitchBendRange,
    PitchBendRangeRegistry, RpnCcEvent, validate_channel,
};

#[test]
fn pitch_bend_range_validates_bounds() {
    assert!(PitchBendRange::new(0, 0).is_ok());
    assert!(PitchBendRange::new(2, 0).is_ok());
    assert!(PitchBendRange::new(48, 50).is_ok());
    assert!(PitchBendRange::new(127, 100).is_ok());

    let err_semi = PitchBendRange::new(128, 0);
    assert!(matches!(err_semi, Err(PbRpnError::InvalidDataByte { .. })));

    let err_cents = PitchBendRange::new(2, 101);
    assert!(matches!(
        err_cents,
        Err(PbRpnError::InvalidCents { cents: 101 })
    ));

    let err_mpe = PitchBendRange::new_mpe_bounded(97, 0);
    assert!(matches!(
        err_mpe,
        Err(PbRpnError::SemitonesOutOfRange {
            semitones: 97,
            max_semitones: 96
        })
    ));
}

#[test]
fn pitch_bend_range_total_cents_and_inc_dec() {
    let base = PitchBendRange::new(12, 34);
    assert!(base.is_ok());
    if let Ok(r) = base {
        assert_eq!(r.total_cents(), 1234);
        assert!((r.total_semitones_f64() - 12.34).abs() < 1e-12);
        let inc = r.increment_by_cent(66);
        assert!(inc.is_ok());
        if let Ok(r2) = inc {
            assert_eq!(r2.semitones(), 13);
            assert_eq!(r2.cents(), 0);
            let dec = r2.decrement_by_cent(1);
            assert_eq!(dec.semitones(), 12);
            assert_eq!(dec.cents(), 99);
        }
    }
    assert_eq!(
        PitchBendRange::standard_default()
            .decrement_by_cent(500)
            .total_cents(),
        0
    );
}

#[test]
fn pitch_bend_14bit_bytes_and_extremes() {
    let center = PitchBend14Bit::center();
    assert_eq!(center.raw(), 8192);
    assert_eq!(center.lsb(), 0);
    assert_eq!(center.msb(), 64);
    assert_eq!(center.signed_offset(), 0);

    let max_val = PitchBend14Bit::from_bytes(127, 127);
    assert!(max_val.is_ok());
    if let Ok(pb) = max_val {
        assert_eq!(pb.raw(), 16383);
        assert_eq!(pb.signed_offset(), 8191);
        assert!(
            (pb.normalized_ratio(PitchBendMappingMode::AsymmetricStandard) - 1.0).abs() < 1e-12
        );
    }

    let min_val = PitchBend14Bit::from_raw(0);
    assert!(min_val.is_ok());
    if let Ok(pb) = min_val {
        assert_eq!(pb.signed_offset(), -8192);
        assert!(
            (pb.normalized_ratio(PitchBendMappingMode::AsymmetricStandard) + 1.0).abs() < 1e-12
        );
        assert!(
            (pb.normalized_ratio(PitchBendMappingMode::SymmetricCenterScale) + 1.0).abs() < 1e-12
        );
    }

    assert!(matches!(
        PitchBend14Bit::from_raw(16384),
        Err(PbRpnError::InvalidPitchBendRaw { raw: 16384 })
    ));
    assert!(matches!(
        PitchBend14Bit::from_bytes(128, 0),
        Err(PbRpnError::InvalidDataByte { .. })
    ));
    assert!(matches!(
        PitchBend14Bit::from_bytes(0, 128),
        Err(PbRpnError::InvalidDataByte { .. })
    ));
}

#[test]
fn pitch_bend_round_trip_precision_within_half_step() {
    let range_res = PitchBendRange::new(48, 0);
    assert!(range_res.is_ok());
    let range = match range_res {
        Ok(r) => r,
        Err(_) => return,
    };

    let half_step = range.max_quantization_error_cents();
    let targets = [
        -4800.0, -1234.5, -100.0, -0.5, 0.0, 12.3, 700.0, 2400.0, 4800.0,
    ];
    for target in targets {
        let encoded = PitchBend14Bit::from_cents_offset(
            target,
            range,
            PitchBendMappingMode::AsymmetricStandard,
        );
        assert!(encoded.is_ok());
        if let Ok(pb) = encoded {
            let decoded = pb.to_cents_offset(range, PitchBendMappingMode::AsymmetricStandard);
            assert!(
                (decoded - target).abs() <= half_step + 1e-9,
                "目标 {target} 音分往返误差过大：解码 {decoded}，半步长上限 {half_step}"
            );
        }
    }

    let zero_range = match PitchBendRange::new(0, 0) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(matches!(
        PitchBend14Bit::from_cents_offset(
            10.0,
            zero_range,
            PitchBendMappingMode::AsymmetricStandard
        ),
        Err(PbRpnError::ZeroRangeConversion)
    ));
    assert!(matches!(
        PitchBend14Bit::from_semitones_offset(
            f64::NAN,
            range,
            PitchBendMappingMode::AsymmetricStandard
        ),
        Err(PbRpnError::NonFiniteInput)
    ));
}

#[test]
fn rpn_sequence_and_null_reset_state_machine() {
    let target = match PitchBendRange::new(24, 50) {
        Ok(r) => r,
        Err(_) => return,
    };
    let seq = match target.to_rpn_cc_sequence(3) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(seq.len(), 6);

    let mut reg = PitchBendRangeRegistry::new();
    let applied = reg.apply_sequence(&seq);
    assert!(applied.is_ok());
    if let Ok(map) = applied {
        assert_eq!(map.get(&3).copied(), Some(target));
    }

    let state = reg.channel_state(3);
    assert!(state.is_ok());
    if let Ok(Some(st)) = state {
        assert_eq!(st.active_rpn(), None);
        assert_eq!(st.current_range(), target);
        assert_eq!(st.committed_updates(), 2);
    }

    let stray = reg.apply_cc(RpnCcEvent {
        channel: 3,
        cc: 6,
        value: 12,
    });
    assert!(matches!(stray, Err(PbRpnError::NoActiveRpn { channel: 3 })));
}

#[test]
fn registry_rejects_other_rpn_and_invalid_controllers() {
    let mut reg = PitchBendRangeRegistry::new();
    assert!(
        reg.apply_cc(RpnCcEvent {
            channel: 0,
            cc: 101,
            value: 0
        })
        .is_ok()
    );
    assert!(
        reg.apply_cc(RpnCcEvent {
            channel: 0,
            cc: 100,
            value: 1
        })
        .is_ok()
    );
    let wrong_rpn = reg.apply_cc(RpnCcEvent {
        channel: 0,
        cc: 6,
        value: 64,
    });
    assert!(matches!(
        wrong_rpn,
        Err(PbRpnError::UnsupportedRpn {
            channel: 0,
            msb: 0,
            lsb: 1
        })
    ));

    let bad_cc = reg.apply_cc(RpnCcEvent {
        channel: 0,
        cc: 7,
        value: 100,
    });
    assert!(matches!(
        bad_cc,
        Err(PbRpnError::UnsupportedController { cc: 7 })
    ));

    assert!(matches!(
        validate_channel(16),
        Err(PbRpnError::InvalidChannel { channel: 16 })
    ));
    let _ = ChannelRpnState::with_default_range(PitchBendRange::standard_default());
}

#[test]
fn mpe_lower_zone_and_precision_audit() {
    let reg_res = PitchBendRangeRegistry::with_mpe_lower_zone(4);
    assert!(reg_res.is_ok());
    let reg = match reg_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert_eq!(reg.active_channels().len(), 5);
    assert_eq!(
        reg.channel_range(0).ok(),
        Some(PitchBendRange::standard_default())
    );
    assert_eq!(
        reg.channel_range(1).ok(),
        Some(PitchBendRange::mpe_member_default())
    );

    let audit = reg.audit_precision(0.5);
    assert!(audit.is_ok());
    if let Ok(report) = audit {
        assert!(report.all_passed);
        assert_eq!(report.entries.len(), 5);
    }

    let strict = reg.audit_precision(0.1);
    assert!(strict.is_ok());
    if let Ok(report) = strict {
        assert!(!report.all_passed);
        assert_eq!(report.entries.get(&0).map(|e| e.within_limit), Some(true));
        assert_eq!(report.entries.get(&1).map(|e| e.within_limit), Some(false));
    }

    assert!(matches!(
        reg.verify_channel_precision(1, 0.1),
        Err(PbRpnError::PrecisionExceeded { channel: 1, .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        PbRpnError::InvalidChannel { channel: 16 },
        PbRpnError::InvalidDataByte {
            label: "数据",
            value: 128,
        },
        PbRpnError::InvalidCents { cents: 101 },
        PbRpnError::InvalidPitchBendRaw { raw: 20000 },
        PbRpnError::SemitonesOutOfRange {
            semitones: 100,
            max_semitones: 96,
        },
        PbRpnError::NoActiveRpn { channel: 0 },
        PbRpnError::UnsupportedRpn {
            channel: 0,
            msb: 0,
            lsb: 2,
        },
        PbRpnError::UnsupportedController { cc: 10 },
        PbRpnError::ZeroRangeConversion,
        PbRpnError::PrecisionThresholdInvalid {
            max_error_cents: "-1".to_string(),
        },
        PbRpnError::PrecisionExceeded {
            channel: 1,
            step_cents_x1000: 586,
            limit_cents_x1000: 100,
        },
        PbRpnError::NonFiniteInput,
        PbRpnError::ArithmeticOverflow,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(
            msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "错误文案缺少简体中文：{msg}"
        );
    }
}
