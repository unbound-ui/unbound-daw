use super::*;

#[test]
fn test_cc14_msb_lsb_pair_and_debounce_window() -> Result<(), String> {
    let config = ParserConfig {
        cc14_pair_window_us: 2_000,
        cc14_msb_only_policy: MsbOnlyFallbackPolicy::FullRangeRepeatMsb,
        cc14_orphan_lsb_policy: OrphanLsbPolicy::Ignore,
        cc14_min_delta_raw14: 4,
        cc14_value_debounce_us: 5_000,
        ..ParserConfig::default()
    };
    let mut parser = MidiCc14NrpnParser::new(config).map_err(|e| e.to_string())?;

    let ev_orphan = parser
        .process_cc(MidiCcMessage::new(0, 33, 50, 100).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev_orphan.is_empty());
    assert_eq!(parser.telemetry().cc14_orphan_lsb_ignored, 1);

    let ev_msb = parser
        .process_cc(MidiCcMessage::new(0, 1, 64, 1_000).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev_msb.is_empty());

    let ev_lsb = parser
        .process_cc(MidiCcMessage::new(0, 33, 12, 1_500).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_lsb.len(), 1);
    match &ev_lsb[0] {
        ParsedMidiEvent::ControlChange14 {
            channel,
            pair_index,
            raw14,
            source,
            timestamp_us,
            ..
        } => {
            assert_eq!(*channel, 0);
            assert_eq!(*pair_index, 1);
            assert_eq!(*raw14, (64 << 7) | 12);
            assert_eq!(*source, UpdateSource::PairedMsbLsb);
            assert_eq!(*timestamp_us, 1_500);
        }
        other => return Err(format!("预期 ControlChange14，实际：{:?}", other)),
    }

    let ev_jitter = parser
        .process_cc(MidiCcMessage::new(0, 33, 14, 2_000).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev_jitter.is_empty());
    assert_eq!(parser.telemetry().cc14_debounce_suppressed, 1);

    let ev_fine = parser
        .process_cc(MidiCcMessage::new(0, 33, 20, 2_500).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_fine.len(), 1);
    match &ev_fine[0] {
        ParsedMidiEvent::ControlChange14 { raw14, source, .. } => {
            assert_eq!(*raw14, (64 << 7) | 20);
            assert_eq!(*source, UpdateSource::LsbFineAdjust);
        }
        other => return Err(format!("预期 LsbFineAdjust，实际：{:?}", other)),
    }

    let ev_end_msb = parser
        .process_cc(MidiCcMessage::new(0, 1, 127, 3_000).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev_end_msb.is_empty());
    let ev_end_lsb = parser
        .process_cc(MidiCcMessage::new(0, 33, 127, 3_100).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_end_lsb.len(), 1);
    assert_eq!(
        parser.last_cc14_value(0, 1).map_err(|e| e.to_string())?,
        Some(16383)
    );

    Ok(())
}

#[test]
fn test_cc14_msb_only_fallback_policies() -> Result<(), String> {
    let mut p_repeat = MidiCc14NrpnParser::new(ParserConfig {
        cc14_pair_window_us: 1_000,
        cc14_msb_only_policy: MsbOnlyFallbackPolicy::FullRangeRepeatMsb,
        ..ParserConfig::default()
    })
    .map_err(|e| e.to_string())?;

    let ev1 = p_repeat
        .process_cc(MidiCcMessage::new(2, 7, 127, 500).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev1.is_empty());

    let flushed = p_repeat.flush_expired(1_500).map_err(|e| e.to_string())?;
    assert_eq!(flushed.len(), 1);
    match &flushed[0] {
        ParsedMidiEvent::ControlChange14 {
            raw14,
            source,
            timestamp_us,
            ..
        } => {
            assert_eq!(*raw14, 16383);
            assert_eq!(*source, UpdateSource::MsbOnlyTimeout);
            assert_eq!(*timestamp_us, 1_500);
        }
        other => return Err(format!("预期 MsbOnlyTimeout，实际：{:?}", other)),
    }

    let mut p_hold = MidiCc14NrpnParser::new(ParserConfig {
        cc14_pair_window_us: 1_000,
        cc14_msb_only_policy: MsbOnlyFallbackPolicy::HoldLastLsb,
        ..ParserConfig::default()
    })
    .map_err(|e| e.to_string())?;

    let _ = p_hold
        .process_cc(MidiCcMessage::new(1, 10, 20, 100).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let _ = p_hold
        .process_cc(MidiCcMessage::new(1, 42, 77, 200).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let _ = p_hold
        .process_cc(MidiCcMessage::new(1, 10, 30, 300).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let ev_hold = p_hold.flush_expired(1_400).map_err(|e| e.to_string())?;
    assert_eq!(ev_hold.len(), 1);
    match &ev_hold[0] {
        ParsedMidiEvent::ControlChange14 { raw14, .. } => {
            assert_eq!(*raw14, (30 << 7) | 77);
        }
        other => return Err(format!("预期保持上次 LSB，实际：{:?}", other)),
    }

    let mut p_zero = MidiCc14NrpnParser::new(ParserConfig {
        cc14_pair_window_us: 0,
        cc14_msb_only_policy: MsbOnlyFallbackPolicy::ZeroLsb,
        ..ParserConfig::default()
    })
    .map_err(|e| e.to_string())?;
    let ev_imm = p_zero
        .process_cc(MidiCcMessage::new(0, 11, 64, 100).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_imm.len(), 1);
    match &ev_imm[0] {
        ParsedMidiEvent::ControlChange14 { raw14, source, .. } => {
            assert_eq!(*raw14, 8192);
            assert_eq!(*source, UpdateSource::MsbOnlyImmediate);
        }
        other => return Err(format!("预期 MsbOnlyImmediate，实际：{:?}", other)),
    }

    Ok(())
}

#[test]
fn test_rpn_and_nrpn_selection_data_entry_and_null_reset() -> Result<(), String> {
    let mut parser = MidiCc14NrpnParser::new(ParserConfig::default()).map_err(|e| e.to_string())?;

    let ev_unselected = parser
        .process_cc(MidiCcMessage::new(0, cc_data_entry_msb(), 12, 100).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert!(ev_unselected.is_empty());
    assert_eq!(parser.telemetry().unselected_data_ignored, 1);

    let _ = parser
        .process_cc(MidiCcMessage::new(0, cc_rpn_msb(), 0, 200).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let ev_sel = parser
        .process_cc(MidiCcMessage::new(0, cc_rpn_lsb(), 1, 210).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_sel.len(), 1);
    assert_eq!(
        ev_sel[0],
        ParsedMidiEvent::ParameterSelected {
            channel: 0,
            kind: ParameterKind::Rpn,
            param_number: 1,
            timestamp_us: 210,
        }
    );
    assert_eq!(
        StandardRpn::from_number(1).map_err(|e| e.to_string())?,
        StandardRpn::ChannelFineTuning
    );
    assert_eq!(StandardRpn::ChannelFineTuning.label_zh(), "通道微调");

    let _ = parser
        .process_cc(MidiCcMessage::new(0, cc_data_entry_msb(), 64, 300).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let ev_val = parser
        .process_cc(MidiCcMessage::new(0, cc_data_entry_lsb(), 0, 310).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_val.len(), 1);
    match &ev_val[0] {
        ParsedMidiEvent::ParameterValue {
            kind,
            param_number,
            raw14,
            source,
            ..
        } => {
            assert_eq!(*kind, ParameterKind::Rpn);
            assert_eq!(*param_number, 1);
            assert_eq!(*raw14, 8192);
            assert_eq!(*source, UpdateSource::PairedMsbLsb);
        }
        other => return Err(format!("预期 RPN ParameterValue，实际：{:?}", other)),
    }

    let _ = parser
        .process_cc(MidiCcMessage::new(0, cc_nrpn_msb(), 5, 400).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(parser.active_parameter(0).map_err(|e| e.to_string())?, None);
    let ev_nrpn_sel = parser
        .process_cc(MidiCcMessage::new(0, cc_nrpn_lsb(), 9, 410).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_nrpn_sel.len(), 1);
    let nrpn_num = (5 << 7) | 9;
    assert_eq!(
        parser.active_parameter(0).map_err(|e| e.to_string())?,
        Some((ParameterKind::Nrpn, nrpn_num))
    );

    let _ = parser
        .process_cc(
            MidiCcMessage::new(0, cc_data_entry_msb(), 100, 500).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    let ev_nrpn_timeout = parser.flush_expired(2_600).map_err(|e| e.to_string())?;
    assert_eq!(ev_nrpn_timeout.len(), 1);
    match &ev_nrpn_timeout[0] {
        ParsedMidiEvent::ParameterValue {
            kind,
            param_number,
            raw14,
            source,
            ..
        } => {
            assert_eq!(*kind, ParameterKind::Nrpn);
            assert_eq!(*param_number, nrpn_num);
            assert_eq!(*raw14, 100 << 7);
            assert_eq!(*source, UpdateSource::MsbOnlyTimeout);
        }
        other => return Err(format!("预期 NRPN 超时提交，实际：{:?}", other)),
    }

    let _ = parser
        .process_cc(MidiCcMessage::new(0, cc_nrpn_msb(), 127, 3_000).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let ev_null = parser
        .process_cc(MidiCcMessage::new(0, cc_nrpn_lsb(), 127, 3_010).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        ev_null,
        vec![ParsedMidiEvent::ParameterNullReset {
            channel: 0,
            kind: ParameterKind::Nrpn,
            timestamp_us: 3_010,
        }]
    );
    assert_eq!(parser.active_parameter(0).map_err(|e| e.to_string())?, None);
    assert_eq!(parser.telemetry().null_resets, 1);

    let ev_after_null = parser
        .process_cc(
            MidiCcMessage::new(0, cc_data_entry_msb(), 50, 3_100).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    assert!(ev_after_null.is_empty());
    assert_eq!(parser.telemetry().unselected_data_ignored, 2);

    Ok(())
}

#[test]
fn test_rpn_nrpn_data_increment_decrement_saturation() -> Result<(), String> {
    let mut parser = MidiCc14NrpnParser::new(ParserConfig {
        increment_mode: IncrementValueMode::UseDataByteOrOne,
        ..ParserConfig::default()
    })
    .map_err(|e| e.to_string())?;

    let init_msgs = encode_parameter_write(3, ParameterKind::Nrpn, 42, 16380, false, 100)
        .map_err(|e| e.to_string())?;
    for msg in init_msgs {
        let _ = parser.process_cc(msg).map_err(|e| e.to_string())?;
    }
    assert_eq!(
        parser
            .last_parameter_value(3, ParameterKind::Nrpn, 42)
            .map_err(|e| e.to_string())?,
        Some(16380)
    );

    let ev_inc = parser
        .process_cc(MidiCcMessage::new(3, cc_data_increment(), 10, 200).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_inc.len(), 1);
    match &ev_inc[0] {
        ParsedMidiEvent::ParameterValue { raw14, source, .. } => {
            assert_eq!(*raw14, 16383);
            assert_eq!(*source, UpdateSource::DataIncrement);
        }
        other => return Err(format!("预期饱和递增至 16383，实际：{:?}", other)),
    }

    let ev_dec_one = parser
        .process_cc(MidiCcMessage::new(3, cc_data_decrement(), 0, 300).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_dec_one.len(), 1);
    match &ev_dec_one[0] {
        ParsedMidiEvent::ParameterValue { raw14, source, .. } => {
            assert_eq!(*raw14, 16382);
            assert_eq!(*source, UpdateSource::DataDecrement);
        }
        other => return Err(format!("预期递减 1 至 16382，实际：{:?}", other)),
    }

    let zero_msgs = encode_parameter_write(3, ParameterKind::Nrpn, 42, 2, false, 400)
        .map_err(|e| e.to_string())?;
    for msg in zero_msgs {
        let _ = parser.process_cc(msg).map_err(|e| e.to_string())?;
    }
    let ev_floor = parser
        .process_cc(MidiCcMessage::new(3, cc_data_decrement(), 5, 500).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev_floor.len(), 1);
    match &ev_floor[0] {
        ParsedMidiEvent::ParameterValue { raw14, .. } => {
            assert_eq!(*raw14, 0);
        }
        other => return Err(format!("预期下界饱和为 0，实际：{:?}", other)),
    }

    Ok(())
}

#[test]
fn test_normalized_float_bidirectional_mapping_roundtrip() -> Result<(), String> {
    for raw in 0..=max_raw_14bit() {
        let uni = raw14_to_unipolar(raw).map_err(|e| e.to_string())?;
        let back_uni =
            unipolar_to_raw14(uni, QuantizeRounding::Nearest).map_err(|e| e.to_string())?;
        assert_eq!(back_uni, raw);

        let bi_sym = raw14_to_bipolar(raw, BipolarCenterMode::SymmetricCenter8192)
            .map_err(|e| e.to_string())?;
        let back_sym = bipolar_to_raw14(
            bi_sym,
            BipolarCenterMode::SymmetricCenter8192,
            QuantizeRounding::Nearest,
        )
        .map_err(|e| e.to_string())?;
        assert_eq!(back_sym, raw);

        let bi_lin =
            raw14_to_bipolar(raw, BipolarCenterMode::LinearMidpoint).map_err(|e| e.to_string())?;
        let back_lin = bipolar_to_raw14(
            bi_lin,
            BipolarCenterMode::LinearMidpoint,
            QuantizeRounding::Nearest,
        )
        .map_err(|e| e.to_string())?;
        assert_eq!(back_lin, raw);
    }

    assert_eq!(
        raw14_to_bipolar(center_raw_14bit(), BipolarCenterMode::SymmetricCenter8192)
            .map_err(|e| e.to_string())?,
        0.0
    );
    assert_eq!(
        bipolar_to_raw14(
            0.0,
            BipolarCenterMode::SymmetricCenter8192,
            QuantizeRounding::Nearest
        )
        .map_err(|e| e.to_string())?,
        8192
    );
    assert_eq!(
        raw14_to_bipolar(0, BipolarCenterMode::SymmetricCenter8192).map_err(|e| e.to_string())?,
        -1.0
    );
    assert_eq!(
        raw14_to_bipolar(16383, BipolarCenterMode::SymmetricCenter8192)
            .map_err(|e| e.to_string())?,
        1.0
    );

    let hz = raw14_to_physical_range(8192, 20.0, 20_000.0).map_err(|e| e.to_string())?;
    let raw_hz = physical_range_to_raw14(hz, 20.0, 20_000.0, QuantizeRounding::Nearest)
        .map_err(|e| e.to_string())?;
    assert_eq!(raw_hz, 8192);

    let floor_val =
        unipolar_to_raw14(0.5 / 16383.0, QuantizeRounding::Floor).map_err(|e| e.to_string())?;
    let ceil_val =
        unipolar_to_raw14(0.5 / 16383.0, QuantizeRounding::Ceil).map_err(|e| e.to_string())?;
    assert_eq!(floor_val, 0);
    assert_eq!(ceil_val, 1);

    Ok(())
}

#[test]
fn test_encoder_decoder_roundtrip_and_determinism() -> Result<(), String> {
    let mut stream = Vec::new();
    stream.extend_from_slice(&encode_cc14_pair(0, 7, 12345, 100).map_err(|e| e.to_string())?);
    stream.extend(
        encode_parameter_write(1, ParameterKind::Rpn, 0, 1536, true, 200)
            .map_err(|e| e.to_string())?,
    );
    stream.extend(
        encode_parameter_write(2, ParameterKind::Nrpn, 1025, 9876, false, 300)
            .map_err(|e| e.to_string())?,
    );
    stream.extend_from_slice(
        &encode_parameter_null_reset(2, ParameterKind::Nrpn, 400).map_err(|e| e.to_string())?,
    );
    stream.push(MidiCcMessage::new(0, 64, 127, 500).map_err(|e| e.to_string())?);

    let mut parser_a =
        MidiCc14NrpnParser::new(ParserConfig::default()).map_err(|e| e.to_string())?;
    let mut parser_b =
        MidiCc14NrpnParser::new(ParserConfig::default()).map_err(|e| e.to_string())?;

    let mut events_a = Vec::new();
    let mut events_b = Vec::new();
    for msg in &stream {
        events_a.extend(parser_a.process_cc(*msg).map_err(|e| e.to_string())?);
        events_b.extend(parser_b.process_cc(*msg).map_err(|e| e.to_string())?);
    }

    assert_eq!(events_a, events_b);
    assert_eq!(
        parser_a.state_digest_fnv1a64(),
        parser_b.state_digest_fnv1a64()
    );
    assert_eq!(
        parser_a.last_cc14_value(0, 7).map_err(|e| e.to_string())?,
        Some(12345)
    );
    assert_eq!(
        parser_a
            .last_parameter_value(1, ParameterKind::Rpn, 0)
            .map_err(|e| e.to_string())?,
        Some(1536)
    );
    assert_eq!(
        parser_a
            .last_parameter_value(2, ParameterKind::Nrpn, 1025)
            .map_err(|e| e.to_string())?,
        Some(9876)
    );
    assert_eq!(
        parser_a.active_parameter(1).map_err(|e| e.to_string())?,
        None
    );
    assert_eq!(
        parser_a.active_parameter(2).map_err(|e| e.to_string())?,
        None
    );
    assert_eq!(parser_a.telemetry().passthrough_cc_count, 1);

    Ok(())
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let errors = [
        validate_channel(16).err(),
        validate_controller(128).err(),
        validate_data_byte(128).err(),
        validate_pair_index(32).err(),
        validate_raw14(16384).err(),
        validate_parameter_number(16384).err(),
        unipolar_to_raw14(f64::NAN, QuantizeRounding::Nearest).err(),
        unipolar_to_raw14(1.5, QuantizeRounding::Nearest).err(),
        bipolar_to_raw14(
            -1.2,
            BipolarCenterMode::SymmetricCenter8192,
            QuantizeRounding::Nearest,
        )
        .err(),
        raw14_to_physical_range(0, 10.0, 5.0).err(),
        encode_parameter_write(0, ParameterKind::Rpn, 16383, 0, false, 0).err(),
        MidiCc14NrpnParser::new(ParserConfig {
            increment_mode: IncrementValueMode::FixedStep(0),
            ..ParserConfig::default()
        })
        .err(),
    ];

    for item in errors {
        match item {
            Some(err) => {
                let msg = err.message_zh();
                assert!(!msg.is_empty());
                assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
            }
            None => assert!(false),
        }
    }
}
