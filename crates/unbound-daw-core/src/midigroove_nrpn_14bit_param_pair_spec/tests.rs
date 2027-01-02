use super::*;

#[test]
fn roundtrip_encode_and_decode_nrpn_with_null_reset() {
    let address = match ParamAddress14::new(ParameterKind::Nrpn, 0x01, 0x20) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let events = match encode_param_write_sequence(2, address, 12_345, 100, 10, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let config = default_nrpn_spec_config();
    let report = match validate_and_decode_cc_stream(&events, &config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    assert_eq!(report.messages.len(), 1);
    assert_eq!(report.messages[0].channel, 2);
    assert_eq!(report.messages[0].address, address);
    assert_eq!(report.messages[0].data.combined(), 12_345);
    assert!(report.messages[0].data.has_lsb);
    assert_eq!(report.null_resets.len(), 1);
    assert_eq!(report.null_resets[0].kind, ParameterKind::Rpn);
    assert_eq!(report.null_resets[0].previous_address, Some(address));
    let summary = report.channel_summaries.get(&2);
    assert!(summary.is_some());
    if let Some(item) = summary {
        assert_eq!(item.decoded_count, 1);
        assert_eq!(item.null_reset_count, 1);
        assert_eq!(item.unique_nrpn_addresses, 1);
        assert!(item.ended_cleanly_with_null);
    }
}

#[test]
fn combine_and_split_14bit_boundaries() {
    assert_eq!(combine_14bit(0, 0), Ok(0));
    assert_eq!(combine_14bit(127, 127), Ok(16_383));
    assert_eq!(split_14bit(0), Ok((0, 0)));
    assert_eq!(split_14bit(16_383), Ok((127, 127)));
    assert_eq!(split_14bit(8_192), Ok((64, 0)));
    assert!(combine_14bit(128, 0).is_err());
    assert!(split_14bit(16_384).is_err());
}

#[test]
fn rejects_missing_final_null_reset_when_required() {
    let address = match ParamAddress14::from_combined(ParameterKind::Rpn, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let events = match encode_param_write_sequence(0, address, 8_192, 0, 5, false, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let strict = default_nrpn_spec_config();
    let err = validate_and_decode_cc_stream(&events, &strict);
    assert!(matches!(
        err,
        Err(NrpnPairError::MissingFinalNullReset { channel: 0, .. })
    ));

    let mut relaxed = strict;
    relaxed.require_null_reset_at_end = false;
    assert!(validate_and_decode_cc_stream(&events, &relaxed).is_ok());
}

#[test]
fn rejects_partial_null_reset() {
    let events = vec![
        CcEvent {
            sequence_index: 0,
            tick: 0,
            channel: 1,
            controller: 101,
            value: 127,
        },
        CcEvent {
            sequence_index: 1,
            tick: 1,
            channel: 1,
            controller: 100,
            value: 0,
        },
    ];
    let config = default_nrpn_spec_config();
    let err = validate_and_decode_cc_stream(&events, &config);
    assert!(matches!(
        err,
        Err(NrpnPairError::PartialNullReset {
            channel: 1,
            kind: ParameterKind::Rpn,
            ..
        })
    ));
}

#[test]
fn rejects_mismatched_address_kind_and_pair_gap() {
    let mismatched = vec![
        CcEvent {
            sequence_index: 0,
            tick: 0,
            channel: 0,
            controller: 99,
            value: 1,
        },
        CcEvent {
            sequence_index: 1,
            tick: 10,
            channel: 0,
            controller: 100,
            value: 2,
        },
    ];
    let config = default_nrpn_spec_config();
    assert!(matches!(
        validate_and_decode_cc_stream(&mismatched, &config),
        Err(NrpnPairError::MismatchedAddressKind { .. })
    ));

    let gap_exceeded = vec![
        CcEvent {
            sequence_index: 0,
            tick: 0,
            channel: 0,
            controller: 99,
            value: 1,
        },
        CcEvent {
            sequence_index: 1,
            tick: 1_200,
            channel: 0,
            controller: 98,
            value: 2,
        },
    ];
    assert!(matches!(
        validate_and_decode_cc_stream(&gap_exceeded, &config),
        Err(NrpnPairError::PairGapExceeded { .. })
    ));
}

#[test]
fn supports_reversed_pair_window_policy() {
    let events = vec![
        CcEvent {
            sequence_index: 0,
            tick: 0,
            channel: 3,
            controller: 98,
            value: 10,
        },
        CcEvent {
            sequence_index: 1,
            tick: 20,
            channel: 3,
            controller: 99,
            value: 2,
        },
        CcEvent {
            sequence_index: 2,
            tick: 30,
            channel: 3,
            controller: 6,
            value: 64,
        },
        CcEvent {
            sequence_index: 3,
            tick: 40,
            channel: 3,
            controller: 38,
            value: 12,
        },
        CcEvent {
            sequence_index: 4,
            tick: 50,
            channel: 3,
            controller: 100,
            value: 127,
        },
        CcEvent {
            sequence_index: 5,
            tick: 60,
            channel: 3,
            controller: 101,
            value: 127,
        },
    ];
    let strict = default_nrpn_spec_config();
    assert!(matches!(
        validate_and_decode_cc_stream(&events, &strict),
        Err(NrpnPairError::MissingAddressMsb { .. })
    ));

    let mut reversed = strict;
    reversed.policy = PairingPolicyKind::AllowReversedPairWithinWindow;
    let report = match validate_and_decode_cc_stream(&events, &reversed) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.messages.len(), 1);
    assert_eq!(report.messages[0].address.msb, 2);
    assert_eq!(report.messages[0].address.lsb, 10);
    assert_eq!(report.messages[0].data.msb, 64);
    assert_eq!(report.messages[0].data.lsb, 12);
}

#[test]
fn supports_incremental_inc_dec_and_detects_overflow() {
    let address = match ParamAddress14::new(ParameterKind::Nrpn, 0, 5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut events = match encode_param_write_sequence(0, address, 100, 0, 5, false, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    events.push(CcEvent {
        sequence_index: 4,
        tick: 30,
        channel: 0,
        controller: 96,
        value: 0,
    });
    events.push(CcEvent {
        sequence_index: 5,
        tick: 40,
        channel: 0,
        controller: 97,
        value: 3,
    });
    let mut reset = match encode_rpn_null_reset(0, 50, 6) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    events.append(&mut reset);

    let config = default_nrpn_spec_config();
    let report = match validate_and_decode_cc_stream(&events, &config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.messages.len(), 3);
    assert_eq!(report.messages[1].data.combined(), 101);
    assert_eq!(report.messages[1].incremental_delta, 1);
    assert_eq!(report.messages[2].data.combined(), 98);
    assert_eq!(report.messages[2].incremental_delta, -3);

    let mut overflow_events = match encode_param_write_sequence(0, address, 16_383, 0, 5, false, 0)
    {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    overflow_events.push(CcEvent {
        sequence_index: 4,
        tick: 30,
        channel: 0,
        controller: 96,
        value: 1,
    });
    assert!(matches!(
        validate_and_decode_cc_stream(&overflow_events, &config),
        Err(NrpnPairError::IncrementalOverflow { .. })
    ));
}

#[test]
fn isolates_state_across_multiple_midi_channels() {
    let nrpn_a = match ParamAddress14::new(ParameterKind::Nrpn, 1, 1) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let rpn_b = match ParamAddress14::new(ParameterKind::Rpn, 0, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut seq_a = match encode_param_write_sequence(0, nrpn_a, 500, 0, 10, true, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut seq_b = match encode_param_write_sequence(5, rpn_b, 8_192, 0, 10, true, 6) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut interleaved = Vec::with_capacity(seq_a.len() + seq_b.len() + 1);
    while !seq_a.is_empty() || !seq_b.is_empty() {
        if !seq_a.is_empty() {
            interleaved.push(seq_a.remove(0));
        }
        if !seq_b.is_empty() {
            interleaved.push(seq_b.remove(0));
        }
    }
    interleaved.push(CcEvent {
        sequence_index: 99,
        tick: 100,
        channel: 5,
        controller: 7,
        value: 100,
    });

    let config = default_nrpn_spec_config();
    let report = match validate_and_decode_cc_stream(&interleaved, &config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.messages.len(), 2);
    assert_eq!(report.null_resets.len(), 2);
    assert_eq!(report.ignored_cc_count, 1);
    assert_eq!(report.seen_channels.len(), 2);
}

#[test]
fn rejects_non_monotonic_tick_and_running_switch_without_null() {
    let address = match ParamAddress14::new(ParameterKind::Nrpn, 0, 1) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let mut events = match encode_param_write_sequence(0, address, 200, 10, 5, false, 0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    events.push(CcEvent {
        sequence_index: 4,
        tick: 100,
        channel: 0,
        controller: 99,
        value: 0,
    });
    let mut strict_switch = default_nrpn_spec_config();
    strict_switch.reject_running_switch_without_null = true;
    assert!(matches!(
        validate_and_decode_cc_stream(&events, &strict_switch),
        Err(NrpnPairError::RunningSwitchWithoutNull { .. })
    ));

    let bad_ticks = vec![
        CcEvent {
            sequence_index: 0,
            tick: 50,
            channel: 0,
            controller: 7,
            value: 64,
        },
        CcEvent {
            sequence_index: 1,
            tick: 49,
            channel: 0,
            controller: 7,
            value: 65,
        },
    ];
    let config = default_nrpn_spec_config();
    assert!(matches!(
        validate_and_decode_cc_stream(&bad_ticks, &config),
        Err(NrpnPairError::NonMonotonicTick { .. })
    ));
}

#[test]
fn error_messages_contain_simplified_chinese_descriptions() {
    let sample = NrpnPairError::MissingFinalNullReset {
        channel: 4,
        address: ParamAddress14 {
            kind: ParameterKind::Nrpn,
            msb: 1,
            lsb: 2,
        },
    };
    let msg = sample.message_zh();
    assert!(msg.contains("通道 4"));
    assert!(msg.contains("空值复位"));
}
