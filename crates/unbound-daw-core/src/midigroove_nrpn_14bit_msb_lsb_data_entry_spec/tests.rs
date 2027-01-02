use super::*;

#[test]
fn param_address_and_data_14bit_roundtrip() {
    let addr = match ParamAddress::new(12, 34) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let packed = addr.to_u14();
    assert_eq!(packed, (12_u16 << 7) | 34);
    assert_eq!(ParamAddress::from_u14(packed), Ok(addr));
    assert!(!addr.is_null());
    assert!(ParamAddress::null_address().is_null());

    let data = match Data14Bit::from_u14(10_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(data.to_u14(), 10_000);
    let norm = data.to_normalized_f64();
    assert!((norm - (10_000.0 / 16_383.0)).abs() < 1e-12);
    assert_eq!(Data14Bit::from_normalized_f64(norm), Ok(data));

    assert!(ParamAddress::new(128, 0).is_err());
    assert!(Data14Bit::from_u14(16_384).is_err());
    assert!(Data14Bit::from_normalized_f64(-0.01).is_err());
    assert!(Data14Bit::from_normalized_f64(f64::NAN).is_err());
}

#[test]
fn atomic_nrpn_14bit_write_and_rpn_null_reset() {
    let addr = match ParamAddress::new(1, 20) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let target = match Data14Bit::from_u14(8_192) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let stream = match encode_param_write(0, ParameterKind::Nrpn, addr, target, 100, 10, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(stream.len(), 6);
    assert!(is_rpn_null_pair(stream[4], stream[5]));

    let mut decoder = NrpnDecoder::with_defaults();
    let events = match decoder.process_batch(&stream) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    assert_eq!(events.len(), 6);
    assert!(matches!(
        events[0],
        NrpnSpecEvent::AddressSelecting {
            channel: 0,
            kind: ParameterKind::Nrpn,
            msb: Some(1),
            lsb: None,
            ..
        }
    ));
    assert!(matches!(
        events[1],
        NrpnSpecEvent::AddressSelected {
            channel: 0,
            kind: ParameterKind::Nrpn,
            address,
            ..
        } if address == addr
    ));
    assert!(matches!(
        events[2],
        NrpnSpecEvent::DataStaged {
            channel: 0,
            msb: Some(64),
            lsb: None,
            ..
        }
    ));
    assert!(matches!(
        events[3],
        NrpnSpecEvent::Committed {
            channel: 0,
            kind: ParameterKind::Nrpn,
            address,
            value,
            saturated: false,
            ..
        } if address == addr && value == target
    ));
    assert!(matches!(
        events[5],
        NrpnSpecEvent::ResetToNull {
            channel: 0,
            previous_kind: Some(ParameterKind::Nrpn),
            previous_address: Some(prev),
            via_kind: ParameterKind::Rpn,
            ..
        } if prev == addr
    ));
    assert_eq!(decoder.active_selection(0), Ok(None));
    assert_eq!(
        decoder.last_value(0, ParameterKind::Nrpn, addr),
        Ok(Some(target))
    );
}

#[test]
fn lsb_before_msb_address_and_data_commit_atomically() {
    let mut decoder = NrpnDecoder::with_defaults();
    let seq = [
        NrpnCcInput {
            channel: 3,
            cc: 98,
            value: 5,
            tick: 0,
        },
        NrpnCcInput {
            channel: 3,
            cc: 99,
            value: 2,
            tick: 1,
        },
        NrpnCcInput {
            channel: 3,
            cc: 38,
            value: 7,
            tick: 2,
        },
        NrpnCcInput {
            channel: 3,
            cc: 6,
            value: 9,
            tick: 3,
        },
    ];
    let events = match decoder.process_batch(&seq) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let expected_addr = match ParamAddress::new(2, 5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let expected_val = match Data14Bit::new(9, 7) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(events[0], NrpnSpecEvent::AddressSelecting { .. }));
    assert!(matches!(
        events[1],
        NrpnSpecEvent::AddressSelected { address, .. } if address == expected_addr
    ));
    assert!(matches!(events[2], NrpnSpecEvent::DataStaged { .. }));
    assert!(matches!(
        events[3],
        NrpnSpecEvent::Committed { value, .. } if value == expected_val
    ));
}

#[test]
fn stray_data_before_selection_and_after_null_reset_are_ignored() {
    let mut decoder = NrpnDecoder::with_defaults();
    let seq = [
        NrpnCcInput {
            channel: 1,
            cc: 6,
            value: 50,
            tick: 0,
        },
        NrpnCcInput {
            channel: 1,
            cc: 38,
            value: 10,
            tick: 1,
        },
        NrpnCcInput {
            channel: 1,
            cc: 96,
            value: 0,
            tick: 2,
        },
        NrpnCcInput {
            channel: 1,
            cc: 97,
            value: 0,
            tick: 3,
        },
    ];
    let events = match decoder.process_batch(&seq) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    for ev in events {
        assert!(matches!(ev, NrpnSpecEvent::StrayDataIgnored { .. }));
    }
    let state = match decoder.channel_state(1) {
        Ok(Some(s)) => s,
        _ => {
            assert!(false, "通道状态应存在");
            return;
        }
    };
    assert_eq!(state.stray_data_count, 4);
    assert_eq!(state.committed_count, 0);
}

#[test]
fn increment_and_decrement_step_and_clamp() {
    let cfg = NrpnSpecConfig {
        commit_mode: NrpnCommitMode::RequireMsbAndLsb,
        increment_step: 100,
        reset_staging_on_address_change: true,
        stale_timeout_ticks: None,
    };
    let mut decoder = match NrpnDecoder::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let addr = match ParamAddress::new(0, 7) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };

    let dec_stream = match encode_param_step(2, ParameterKind::Nrpn, addr, false, 2, 0, 1, false) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let dec_events = match decoder.process_batch(&dec_stream) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(
        dec_events[2],
        NrpnSpecEvent::Committed {
            value,
            saturated: true,
            ..
        } if value.to_u14() == 0
    ));

    let inc_stream = match encode_param_step(2, ParameterKind::Nrpn, addr, true, 3, 10, 1, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let inc_events = match decoder.process_batch(&inc_stream) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(
        inc_events[4],
        NrpnSpecEvent::Committed {
            value,
            saturated: false,
            ..
        } if value.to_u14() == 300
    ));
    assert_eq!(
        decoder.last_value(2, ParameterKind::Nrpn, addr),
        Ok(Data14Bit::from_u14(300).ok())
    );
    assert_eq!(decoder.active_selection(2), Ok(None));
}

#[test]
fn stale_timeout_discards_incomplete_staging() {
    let cfg = NrpnSpecConfig {
        commit_mode: NrpnCommitMode::RequireMsbAndLsb,
        increment_step: 1,
        reset_staging_on_address_change: true,
        stale_timeout_ticks: Some(50),
    };
    let mut decoder = match NrpnDecoder::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let seq = [
        NrpnCcInput {
            channel: 0,
            cc: 99,
            value: 3,
            tick: 0,
        },
        NrpnCcInput {
            channel: 0,
            cc: 98,
            value: 4,
            tick: 100,
        },
    ];
    let events = match decoder.process_batch(&seq) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(
        events[1],
        NrpnSpecEvent::AddressSelecting {
            msb: None,
            lsb: Some(4),
            ..
        }
    ));
}

#[test]
fn audit_cc_stream_and_error_display_chinese() {
    let addr = match ParamAddress::new(4, 12) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let val = match Data14Bit::from_u14(12_345) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut stream = match encode_param_write(5, ParameterKind::Nrpn, addr, val, 0, 5, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    stream.push(NrpnCcInput {
        channel: 5,
        cc: 7,
        value: 100,
        tick: 100,
    });
    stream.push(NrpnCcInput {
        channel: 6,
        cc: 99,
        value: 1,
        tick: 110,
    });

    let audit = match audit_cc_stream(NrpnSpecConfig::default(), &stream) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(audit.total_inputs, 8);
    assert_eq!(audit.committed_count, 1);
    assert_eq!(audit.null_reset_count, 1);
    assert_eq!(audit.ignored_non_param_count, 1);
    assert_eq!(audit.stray_data_count, 0);
    assert!(audit.pending_incomplete_channels.contains(&6));
    assert_eq!(
        audit.final_values.get(&(5, ParameterKind::Nrpn, addr)),
        Some(&val)
    );

    assert!(audit_cc_stream(NrpnSpecConfig::default(), &[]).is_err());
    assert!(format!("{}", NrpnSpecError::InvalidChannel { channel: 16 }).contains("通道"));
    assert!(format!("{}", NrpnSpecError::EmptyStream).contains("不能为空"));
    assert!(is_nrpn_cc(99) && is_nrpn_cc(98) && !is_nrpn_cc(100));
    assert!(is_rpn_cc(101) && is_rpn_cc(100) && !is_rpn_cc(99));
    assert!(is_data_cc(6) && is_data_cc(38) && is_data_cc(96) && is_data_cc(97));
}

#[test]
fn allow_msb_only_and_immediate_modes() {
    let addr = match ParamAddress::new(0, 1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let mut d_msb = match NrpnDecoder::new(NrpnSpecConfig {
        commit_mode: NrpnCommitMode::AllowMsbOnly,
        increment_step: 1,
        reset_staging_on_address_change: true,
        stale_timeout_ticks: None,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let seq = [
        NrpnCcInput {
            channel: 0,
            cc: 99,
            value: 0,
            tick: 0,
        },
        NrpnCcInput {
            channel: 0,
            cc: 98,
            value: 1,
            tick: 1,
        },
        NrpnCcInput {
            channel: 0,
            cc: 6,
            value: 32,
            tick: 2,
        },
    ];
    let evs = match d_msb.process_batch(&seq) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(
        evs[2],
        NrpnSpecEvent::Committed {
            address,
            value,
            ..
        } if address == addr && value.msb == 32 && value.lsb == 0
    ));

    let mut d_imm = match NrpnDecoder::new(NrpnSpecConfig {
        commit_mode: NrpnCommitMode::ImmediatePerByte,
        increment_step: 1,
        reset_staging_on_address_change: true,
        stale_timeout_ticks: None,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let seq2 = [
        NrpnCcInput {
            channel: 0,
            cc: 101,
            value: 0,
            tick: 0,
        },
        NrpnCcInput {
            channel: 0,
            cc: 100,
            value: 0,
            tick: 1,
        },
        NrpnCcInput {
            channel: 0,
            cc: 6,
            value: 12,
            tick: 2,
        },
        NrpnCcInput {
            channel: 0,
            cc: 38,
            value: 34,
            tick: 3,
        },
    ];
    let evs2 = match d_imm.process_batch(&seq2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(matches!(
        evs2[2],
        NrpnSpecEvent::Committed {
            kind: ParameterKind::Rpn,
            value,
            ..
        } if value.msb == 12 && value.lsb == 0
    ));
    assert!(matches!(
        evs2[3],
        NrpnSpecEvent::Committed {
            kind: ParameterKind::Rpn,
            value,
            ..
        } if value.msb == 12 && value.lsb == 34
    ));
}
