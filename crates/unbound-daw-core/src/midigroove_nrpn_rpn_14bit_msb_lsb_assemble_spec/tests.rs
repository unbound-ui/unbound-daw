use super::*;

fn cc_msg(channel: u8, tick: u64, cc: u8, value: u8) -> ControlChangeInput {
    ControlChangeInput {
        channel,
        tick,
        cc,
        value,
    }
}

#[test]
fn pack_and_unpack_roundtrip_boundaries() {
    let cases = [0u16, 1, 127, 128, 8192, 16_382, 16_383];
    for val in cases {
        let unpacked = unpack_14bit(val);
        assert!(unpacked.is_ok());
        let (msb, lsb) = match unpacked {
            Ok(pair) => pair,
            Err(_) => return,
        };
        let packed = pack_14bit(msb, lsb);
        assert_eq!(packed, Ok(val));
    }
    assert_eq!(
        unpack_14bit(16_384),
        Err(ParamAssembleError::ValueOutOf14BitRange { value: 16_384 })
    );
    assert_eq!(
        pack_14bit(128, 0),
        Err(ParamAssembleError::DataByteOutOfRange {
            cc: cc_data_entry_msb(),
            value: 128
        })
    );
    assert_eq!(
        pack_14bit(0, 128),
        Err(ParamAssembleError::DataByteOutOfRange {
            cc: cc_data_entry_lsb(),
            value: 128
        })
    );
}

#[test]
fn rpn_assemble_and_null_reset_flow() {
    let mut assembler = ParamAssembler::new(AssemblerConfig::default());
    let batch = [
        cc_msg(0, 0, cc_rpn_msb(), 0),
        cc_msg(0, 10, cc_rpn_lsb(), 0),
        cc_msg(0, 20, cc_data_entry_msb(), 12),
        cc_msg(0, 30, cc_data_entry_lsb(), 34),
        cc_msg(0, 40, cc_rpn_msb(), 127),
        cc_msg(0, 50, cc_rpn_lsb(), 127),
    ];

    let summary = match assembler.process_batch(&batch) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(summary.total_inputs, 6);
    assert_eq!(summary.pending_count, 3);
    assert_eq!(summary.assembled_events.len(), 2);
    assert_eq!(summary.reset_reports.len(), 1);
    assert_eq!(summary.assembled_events[0].value_14bit, 12 * 128);
    assert_eq!(summary.assembled_events[1].value_14bit, 12 * 128 + 34);
    assert_eq!(
        summary.assembled_events[0].key.classify_rpn(),
        Some(KnownRpn::PitchBendSensitivity)
    );
    assert!(summary.active_channels_after.is_empty());
    assert_eq!(
        summary.reset_reports[0].previous_key,
        Some(ParameterKey {
            kind: ParamKind::Rpn,
            msb: 0,
            lsb: 0,
        })
    );
}

#[test]
fn nrpn_assemble_increment_decrement_clamped() {
    let mut assembler = ParamAssembler::new(AssemblerConfig::default());
    let batch = [
        cc_msg(2, 0, cc_nrpn_msb(), 1),
        cc_msg(2, 1, cc_nrpn_lsb(), 5),
        cc_msg(2, 2, cc_data_entry_msb(), 127),
        cc_msg(2, 3, cc_data_entry_lsb(), 126),
        cc_msg(2, 4, cc_data_increment(), 10),
        cc_msg(2, 5, cc_data_decrement(), 20),
    ];

    let summary = match assembler.process_batch(&batch) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(summary.assembled_events.len(), 4);
    assert_eq!(summary.assembled_events[0].value_14bit, 127 * 128);
    assert_eq!(summary.assembled_events[1].value_14bit, 16_382);
    assert_eq!(summary.assembled_events[2].value_14bit, 16_383);
    assert_eq!(summary.assembled_events[3].value_14bit, 16_363);
    assert_eq!(
        summary.event_count_by_channel.get(&2).copied(),
        Some(4usize)
    );
}

#[test]
fn reset_lsb_policy_vs_emit_on_both() {
    let mut keep_lsb = ParamAssembler::new(AssemblerConfig {
        data_entry_policy: DataEntryPolicy::EmitOnMsbAndLsb,
        ..AssemblerConfig::default()
    });
    let batch = [
        cc_msg(1, 0, cc_nrpn_msb(), 3),
        cc_msg(1, 1, cc_nrpn_lsb(), 4),
        cc_msg(1, 2, cc_data_entry_msb(), 10),
        cc_msg(1, 3, cc_data_entry_lsb(), 25),
        cc_msg(1, 4, cc_data_entry_msb(), 11),
    ];

    let summary = match keep_lsb.process_batch(&batch) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };

    assert_eq!(summary.assembled_events[2].value_14bit, 11 * 128 + 25);
}

#[test]
fn clear_on_any_null_byte_resets_immediately() {
    let mut assembler = ParamAssembler::new(AssemblerConfig {
        reset_policy: ResetPolicy::ClearOnAnyNullByte,
        ..AssemblerConfig::default()
    });
    let _ = assembler.process(cc_msg(0, 0, cc_rpn_msb(), 0));
    let _ = assembler.process(cc_msg(0, 1, cc_rpn_lsb(), 1));
    let outcome = assembler.process(cc_msg(0, 2, cc_rpn_msb(), 127));
    assert_eq!(
        outcome,
        Ok(AssembleOutcome::Reset(ResetReport {
            channel: 0,
            tick: 2,
            kind: ParamKind::Rpn,
            previous_key: Some(ParameterKey {
                kind: ParamKind::Rpn,
                msb: 0,
                lsb: 1,
            }),
        }))
    );
    assert_eq!(assembler.active_parameter(0), Ok(None));
}

#[test]
fn strict_error_reporting_chinese_messages() {
    let mut assembler = ParamAssembler::new(AssemblerConfig::default());

    let err_ch = assembler.process(cc_msg(16, 0, cc_rpn_msb(), 0));
    assert_eq!(
        err_ch,
        Err(ParamAssembleError::InvalidChannel { channel: 16 })
    );
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("MIDI 通道编号越界"));
    }

    let err_missing = assembler.process(cc_msg(0, 1, cc_data_entry_msb(), 64));
    assert_eq!(
        err_missing,
        Err(ParamAssembleError::MissingActiveParameter {
            channel: 0,
            cc: cc_data_entry_msb(),
        })
    );
    if let Err(err) = err_missing {
        assert!(err.to_string().contains("当前无已激活"));
    }

    let _ = assembler.process(cc_msg(0, 2, cc_rpn_msb(), 0));
    let err_incomplete = assembler.process(cc_msg(0, 3, cc_data_entry_msb(), 10));
    assert_eq!(
        err_incomplete,
        Err(ParamAssembleError::IncompleteParameterAddress {
            channel: 0,
            kind: ParamKind::Rpn,
            cc: cc_data_entry_msb(),
        })
    );
    if let Err(err) = err_incomplete {
        assert!(err.to_string().contains("地址不完整"));
    }
}

#[test]
fn non_strict_mode_ignores_missing_and_non_param_cc() {
    let mut assembler = ParamAssembler::new(AssemblerConfig {
        reject_missing_active_parameter: false,
        require_complete_address_for_data: false,
        ..AssemblerConfig::default()
    });
    let batch = [
        cc_msg(3, 0, cc_data_entry_msb(), 50),
        cc_msg(3, 1, 74, 100),
        cc_msg(3, 2, cc_rpn_msb(), 0),
        cc_msg(3, 3, cc_data_entry_lsb(), 12),
    ];
    let summary = match assembler.process_batch(&batch) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(summary.ignored_count, 3);
    assert_eq!(summary.pending_count, 1);
    assert!(summary.assembled_events.is_empty());
}

#[test]
fn batch_rejects_empty_and_out_of_order_ticks() {
    let mut assembler = ParamAssembler::new(AssemblerConfig::default());
    assert_eq!(
        assembler.process_batch(&[]),
        Err(ParamAssembleError::EmptyBatch)
    );
    let unordered = [
        cc_msg(0, 20, cc_rpn_msb(), 0),
        cc_msg(0, 10, cc_rpn_lsb(), 0),
    ];
    assert_eq!(
        assembler.process_batch(&unordered),
        Err(ParamAssembleError::ChannelOrderViolation {
            previous_tick: 20,
            current_tick: 10,
        })
    );
}
