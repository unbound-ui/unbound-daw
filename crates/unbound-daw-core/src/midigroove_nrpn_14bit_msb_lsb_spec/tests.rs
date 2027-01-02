use super::*;

#[test]
fn address_and_value_roundtrip() {
    let addr = NrpnAddress::new(0x12, 0x34);
    assert!(addr.is_ok());
    if let Ok(a) = addr {
        assert_eq!(a.msb(), 0x12);
        assert_eq!(a.lsb(), 0x34);
        assert_eq!(a.combined(), (0x12 << 7) | 0x34);
        assert!(!a.is_null());
        assert_eq!(NrpnAddress::from_combined(a.combined()), Ok(a));
    }

    let null_addr = NrpnAddress::null();
    assert!(null_addr.is_null());
    assert_eq!(null_addr.combined(), 16_383);

    let val = NrpnValue::from_msb_lsb(64, 1);
    assert!(val.is_ok());
    if let Ok(v) = val {
        assert_eq!(v.raw(), 8193);
        assert_eq!(v.msb(), 64);
        assert_eq!(v.lsb(), 1);
        assert!(v.normalized() > 0.5);
    }
}

#[test]
fn validation_rejects_out_of_range_and_unsupported_cc() {
    assert_eq!(
        NrpnControlMessage::new(16, cc_nrpn_msb(), 0),
        Err(NrpnError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        NrpnControlMessage::new(0, cc_data_entry_msb(), 128),
        Err(NrpnError::InvalidDataByte { cc: 6, value: 128 })
    );
    assert_eq!(
        NrpnControlMessage::new(0, 74, 64),
        Err(NrpnError::UnsupportedCc { cc: 74 })
    );
    assert_eq!(
        NrpnAddress::from_combined(16_384),
        Err(NrpnError::InvalidAddressValue { value: 16_384 })
    );
    assert_eq!(
        NrpnValue::from_raw(16_384),
        Err(NrpnError::InvalidParameterValue { value: 16_384 })
    );
    let err = NrpnError::NoActiveParameter { channel: 3, cc: 6 };
    assert!(err.to_string().contains("通道 3"));
    assert!(err.to_string().contains("CC6"));
}

#[test]
fn require_complete_pair_assembly_and_null_reset() {
    let mut decoder =
        NrpnDecoder::new(NrpnEmitPolicy::RequireCompletePair, NrpnStepMode::SingleLsb);
    let addr = match NrpnAddress::new(10, 20) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let value = match NrpnValue::from_raw(10_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let msgs = match NrpnEncoder::encode_parameter_value(2, addr, value, true) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(msgs.len(), 6);

    let events = match decoder.process_batch(&msgs) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        events[0],
        NrpnEvent::ParameterSelectionPending {
            channel: 2,
            msb: Some(10),
            lsb: None,
        }
    );
    assert_eq!(
        events[1],
        NrpnEvent::ParameterSelected {
            channel: 2,
            address: addr,
        }
    );
    assert_eq!(
        events[2],
        NrpnEvent::DataAssemblyPending {
            channel: 2,
            address: addr,
            msb: Some(value.msb()),
            lsb: None,
        }
    );
    assert_eq!(
        events[3],
        NrpnEvent::ParameterCommitted {
            channel: 2,
            address: addr,
            value,
            from_step: false,
        }
    );
    assert_eq!(
        events[4],
        NrpnEvent::ParameterSelectionPending {
            channel: 2,
            msb: Some(127),
            lsb: None,
        }
    );
    assert_eq!(
        events[5],
        NrpnEvent::NullParameterReset {
            channel: 2,
            previous: Some(addr),
        }
    );
    assert_eq!(decoder.active_channel_count(), 0);
}

#[test]
fn emit_on_msb_and_lsb_order_agnostic_selection() {
    let mut decoder = NrpnDecoder::new(NrpnEmitPolicy::EmitOnMsbAndLsb, NrpnStepMode::SingleLsb);
    let m_lsb = match NrpnControlMessage::new(0, cc_nrpn_lsb(), 5) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let m_msb = match NrpnControlMessage::new(0, cc_nrpn_msb(), 3) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let d_msb = match NrpnControlMessage::new(0, cc_data_entry_msb(), 16) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let d_lsb = match NrpnControlMessage::new(0, cc_data_entry_lsb(), 9) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let events = match decoder.process_batch(&[m_lsb, m_msb, d_msb, d_lsb]) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let expected_addr = match NrpnAddress::new(3, 5) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        events[1],
        NrpnEvent::ParameterSelected {
            channel: 0,
            address: expected_addr,
        }
    );
    let first_val = match NrpnValue::from_msb_lsb(16, 0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let second_val = match NrpnValue::from_msb_lsb(16, 9) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        events[2],
        NrpnEvent::ParameterCommitted {
            channel: 0,
            address: expected_addr,
            value: first_val,
            from_step: false,
        }
    );
    assert_eq!(
        events[3],
        NrpnEvent::ParameterCommitted {
            channel: 0,
            address: expected_addr,
            value: second_val,
            from_step: false,
        }
    );
}

#[test]
fn increment_decrement_saturating_and_step_modes() {
    let mut decoder =
        NrpnDecoder::new(NrpnEmitPolicy::RequireCompletePair, NrpnStepMode::SingleMsb);
    let addr = match NrpnAddress::new(1, 2) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let start = match NrpnValue::from_raw(16_300) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let setup = match NrpnEncoder::encode_parameter_value(4, addr, start, false) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(decoder.process_batch(&setup).is_ok());

    let inc_msg = match NrpnControlMessage::new(4, cc_data_increment(), 0) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let inc_event = decoder.process(inc_msg);
    let max_val = match NrpnValue::from_raw(16_383) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        inc_event,
        Ok(NrpnEvent::ParameterCommitted {
            channel: 4,
            address: addr,
            value: max_val,
            from_step: true,
        })
    );

    let dec_msg = match NrpnControlMessage::new(4, cc_data_decrement(), 0) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let dec_event = decoder.process(dec_msg);
    let after_dec = match NrpnValue::from_raw(16_255) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        dec_event,
        Ok(NrpnEvent::ParameterCommitted {
            channel: 4,
            address: addr,
            value: after_dec,
            from_step: true,
        })
    );
}

#[test]
fn custom_step_and_zero_floor() {
    let mut decoder = NrpnDecoder::new(
        NrpnEmitPolicy::RequireCompletePair,
        NrpnStepMode::Custom(500),
    );
    let addr = match NrpnAddress::new(0, 7) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let dec_seq = match NrpnEncoder::encode_decrement(1, addr, 1, false) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let events = match decoder.process_batch(&dec_seq) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let zero_val = match NrpnValue::from_raw(0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        events[2],
        NrpnEvent::ParameterCommitted {
            channel: 1,
            address: addr,
            value: zero_val,
            from_step: true,
        }
    );

    let inc_seq = match NrpnEncoder::encode_increment(1, addr, 1, false) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let events_inc = match decoder.process_batch(&inc_seq) {
        Ok(ev) => ev,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let val_500 = match NrpnValue::from_raw(500) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        events_inc[2],
        NrpnEvent::ParameterCommitted {
            channel: 1,
            address: addr,
            value: val_500,
            from_step: true,
        }
    );
}

#[test]
fn rpn_preemption_and_strict_missing_param() {
    let mut decoder =
        NrpnDecoder::new(NrpnEmitPolicy::RequireCompletePair, NrpnStepMode::SingleLsb)
            .with_strict_missing_param(true);
    let data_msg = match NrpnControlMessage::new(5, cc_data_entry_msb(), 10) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        decoder.process(data_msg),
        Err(NrpnError::NoActiveParameter { channel: 5, cc: 6 })
    );

    let addr = match NrpnAddress::new(2, 3) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let m1 = match NrpnControlMessage::new(5, cc_nrpn_msb(), addr.msb()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let m2 = match NrpnControlMessage::new(5, cc_nrpn_lsb(), addr.lsb()) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(decoder.process_batch(&[m1, m2]).is_ok());

    let rpn_msg = match NrpnControlMessage::new(5, cc_rpn_msb(), 0) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        decoder.process(rpn_msg),
        Ok(NrpnEvent::RpnPreempted {
            channel: 5,
            previous: Some(addr),
            rpn_cc: 101,
        })
    );
    assert_eq!(decoder.active_channel_count(), 0);
}

#[test]
fn non_strict_missing_param_and_snapshot_isolation() {
    let mut decoder =
        NrpnDecoder::new(NrpnEmitPolicy::RequireCompletePair, NrpnStepMode::SingleLsb);
    let orphan = match NrpnControlMessage::new(7, cc_data_entry_lsb(), 42) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(
        decoder.process(orphan),
        Ok(NrpnEvent::IgnoredNoActiveParameter {
            channel: 7,
            cc: 38,
            value: 42,
        })
    );

    let state = match decoder.channel_state(7) {
        Ok(Some(s)) => s,
        _ => {
            assert!(false, "预期通道 7 状态存在");
            return;
        }
    };
    let snap = state.snapshot(7);
    assert_eq!(snap.counters.ignored_count, 1);
    assert!(snap.active_address.is_none());
    assert!(snap.known_values.is_empty());
    assert!(snap.seen_parameters.is_empty());

    let addr_a = match NrpnAddress::new(4, 1) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let val_a = match NrpnValue::from_raw(4096) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let msgs_a = match NrpnEncoder::encode_parameter_value(7, addr_a, val_a, false) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(decoder.process_batch(&msgs_a).is_ok());

    let reset_event = decoder.reset_channel(7);
    assert_eq!(
        reset_event,
        Ok(NrpnEvent::NullParameterReset {
            channel: 7,
            previous: Some(addr_a),
        })
    );
    assert!(decoder.process(orphan).is_ok());

    if let Ok(Some(s)) = decoder.channel_state(7) {
        assert_eq!(s.last_value(addr_a), Some(val_a));
        assert!(s.seen_parameters().contains(&addr_a));
        let counters = s.counters();
        assert_eq!(counters.commit_count, 1);
        assert_eq!(counters.reset_count, 1);
        assert_eq!(counters.ignored_count, 2);
    } else {
        assert!(false, "预期通道 7 状态仍存在");
    }

    decoder.reset_all();
    assert_eq!(decoder.active_channel_count(), 0);
}
