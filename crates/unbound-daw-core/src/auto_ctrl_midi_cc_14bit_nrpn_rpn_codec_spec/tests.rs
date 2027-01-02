use super::{
    CodecError, CodecSpec, DataResolution, DecodedParamEvent, EncodeOptions, MidiCcMessage,
    NrpnRpnCodec, ParamAddress, ParamDescriptor, ParamKind, RpnStandardId, combine_u14,
    normalized_to_value, split_u14, value_to_normalized,
};

#[test]
fn split_and_combine_u14_boundaries() -> Result<(), CodecError> {
    for value in [0_u16, 1, 127, 128, 8192, 16382, 16383] {
        let (msb, lsb) = split_u14(value)?;
        assert!(msb <= 127);
        assert!(lsb <= 127);
        assert_eq!(combine_u14(msb, lsb)?, value);
    }
    assert_eq!(
        split_u14(16384),
        Err(CodecError::InvalidValue14 { value: 16384 })
    );
    assert_eq!(
        combine_u14(128, 0),
        Err(CodecError::InvalidDataByte { value: 128 })
    );
    assert_eq!(
        combine_u14(0, 128),
        Err(CodecError::InvalidDataByte { value: 128 })
    );
    Ok(())
}

#[test]
fn midi_cc_message_validation_and_status_bytes() -> Result<(), CodecError> {
    let msg = MidiCcMessage::new(3, 99, 12)?;
    assert_eq!(msg.channel(), 3);
    assert_eq!(msg.controller(), 99);
    assert_eq!(msg.value(), 12);
    assert_eq!(msg.to_status_bytes(), [0xB3, 99, 12]);

    assert_eq!(
        MidiCcMessage::new(16, 6, 0),
        Err(CodecError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        MidiCcMessage::new(0, 128, 0),
        Err(CodecError::InvalidController { controller: 128 })
    );
    assert_eq!(
        MidiCcMessage::new(0, 6, 128),
        Err(CodecError::InvalidDataByte { value: 128 })
    );
    Ok(())
}

#[test]
fn standard_rpn_address_mapping() -> Result<(), CodecError> {
    let fine = RpnStandardId::ChannelFineTuning.to_address();
    assert_eq!(fine.kind(), ParamKind::Rpn);
    assert_eq!(fine.msb(), 0);
    assert_eq!(fine.lsb(), 1);
    assert_eq!(fine.to_u14(), 1);
    assert_eq!(
        RpnStandardId::from_address(fine),
        Some(RpnStandardId::ChannelFineTuning)
    );

    let null_rpn = ParamAddress::null_rpn();
    assert!(null_rpn.is_null());
    assert_eq!(
        RpnStandardId::from_address(null_rpn),
        Some(RpnStandardId::Null)
    );

    let nrpn = ParamAddress::from_u14(ParamKind::Nrpn, 1)?;
    assert_eq!(RpnStandardId::from_address(nrpn), None);
    Ok(())
}

#[test]
fn nrpn_14bit_roundtrip_with_null_reset() -> Result<(), CodecError> {
    let mut codec = NrpnRpnCodec::default();
    let addr = ParamAddress::new(ParamKind::Nrpn, 0x0A, 0x2B)?;
    let opts = EncodeOptions {
        resolution: DataResolution::FourteenBit,
        include_null_reset: true,
        reuse_active_parameter: false,
        omit_unchanged_lsb: false,
    };

    let messages = codec.encode_value(2, addr, 12345, opts)?;
    assert_eq!(messages.len(), 6);
    assert_eq!(messages[0].controller(), 99);
    assert_eq!(messages[1].controller(), 98);
    assert_eq!(messages[2].controller(), 6);
    assert_eq!(messages[3].controller(), 38);
    assert_eq!(messages[4].controller(), 99);
    assert_eq!(messages[5].controller(), 98);

    let mut decoder = NrpnRpnCodec::default();
    let events = decoder.decode_stream(&messages)?;
    assert_eq!(
        events,
        vec![
            DecodedParamEvent::ValueSet {
                channel: 2,
                address: addr,
                value: 12345,
                resolution: DataResolution::FourteenBit,
            },
            DecodedParamEvent::NullSelected {
                channel: 2,
                kind: ParamKind::Nrpn,
            },
        ]
    );
    assert!(codec.verify_roundtrip(2, addr, 12345, opts)?);
    Ok(())
}

#[test]
fn running_parameter_and_omit_unchanged_lsb() -> Result<(), CodecError> {
    let mut encoder = NrpnRpnCodec::default();
    let addr = ParamAddress::from_u14(ParamKind::Nrpn, 512)?;
    let first_opts = EncodeOptions {
        resolution: DataResolution::FourteenBit,
        include_null_reset: false,
        reuse_active_parameter: true,
        omit_unchanged_lsb: true,
    };

    let msg1 = encoder.encode_value(0, addr, (10 << 7) | 42, first_opts)?;
    assert_eq!(msg1.len(), 4);

    let msg2 = encoder.encode_value(0, addr, (11 << 7) | 42, first_opts)?;
    assert_eq!(msg2.len(), 1);
    assert_eq!(msg2[0].controller(), 6);
    assert_eq!(msg2[0].value(), 11);
    assert_eq!(encoder.stats().running_parameter_hits, 1);

    let mut decoder = NrpnRpnCodec::new(CodecSpec {
        emit_on_msb_only: true,
        ..CodecSpec::default()
    });
    let ev1 = decoder.decode_stream(&msg1)?;
    let ev2 = decoder.decode_stream(&msg2)?;
    assert_eq!(ev1.len(), 2);
    assert_eq!(
        ev2,
        vec![DecodedParamEvent::ValueSet {
            channel: 0,
            address: addr,
            value: (11 << 7) | 42,
            resolution: DataResolution::FourteenBit,
        }]
    );
    Ok(())
}

#[test]
fn registry_validation_and_seven_bit_rpn() -> Result<(), CodecError> {
    let mut codec = NrpnRpnCodec::default();
    codec.register_standard_rpns()?;
    assert!(codec.registered_params().len() >= 5);

    let dup = ParamDescriptor::new(
        ParamKind::Rpn,
        RpnStandardId::ChannelFineTuning.to_address().to_u14(),
        "重复微调",
        0,
        16383,
        8192,
        DataResolution::FourteenBit,
    )?;
    assert_eq!(
        codec.register_param(dup),
        Err(CodecError::DuplicateParameterRegistration {
            kind: ParamKind::Rpn,
            param: 1,
        })
    );

    let coarse = RpnStandardId::ChannelCoarseTuning.to_address();
    let opts = EncodeOptions {
        resolution: DataResolution::SevenBit,
        ..EncodeOptions::default()
    };
    let msgs = codec.encode_value(1, coarse, 64, opts)?;
    assert_eq!(msgs.len(), 3);
    let events = codec.decode_channel_stream(1, &msgs)?;
    assert_eq!(
        events,
        vec![DecodedParamEvent::ValueSet {
            channel: 1,
            address: coarse,
            value: 64,
            resolution: DataResolution::SevenBit,
        }]
    );

    let out_of_range = codec.encode_value(1, coarse, 128, opts);
    assert!(matches!(
        out_of_range,
        Err(CodecError::ValueOutOfRange {
            value: 128,
            min: 0,
            max: 127
        })
    ));
    Ok(())
}

#[test]
fn increment_decrement_and_null_guard() -> Result<(), CodecError> {
    let mut codec = NrpnRpnCodec::default();
    let addr = ParamAddress::new(ParamKind::Nrpn, 1, 2)?;
    let inc = codec.encode_increment(4, addr, 3, false)?;
    let dec = codec.encode_decrement(4, addr, 1, true)?;

    let mut decoder = NrpnRpnCodec::default();
    let inc_events = decoder.decode_stream(&inc)?;
    let dec_events = decoder.decode_stream(&dec)?;
    assert_eq!(
        inc_events,
        vec![DecodedParamEvent::Increment {
            channel: 4,
            address: addr,
            step: 3,
        }]
    );
    assert_eq!(
        dec_events,
        vec![
            DecodedParamEvent::Decrement {
                channel: 4,
                address: addr,
                step: 1,
            },
            DecodedParamEvent::NullSelected {
                channel: 4,
                kind: ParamKind::Nrpn,
            },
        ]
    );

    let stray = MidiCcMessage::new(4, 6, 64)?;
    assert_eq!(
        decoder.decode_cc(stray),
        Err(CodecError::NullParameterSelected { channel: 4 })
    );

    let mut lenient = NrpnRpnCodec::new(CodecSpec {
        ignore_null_data_entry: true,
        ..CodecSpec::default()
    });
    let _ = lenient.encode_null_reset(4, ParamKind::Nrpn)?;
    assert_eq!(lenient.decode_cc(stray)?, None);
    assert_eq!(lenient.stats().ignored_cc_messages, 1);
    Ok(())
}

#[test]
fn normalized_conversion_and_channel_isolation() -> Result<(), CodecError> {
    assert_eq!(normalized_to_value(0.0, DataResolution::FourteenBit)?, 0);
    assert_eq!(
        normalized_to_value(1.0, DataResolution::FourteenBit)?,
        16383
    );
    assert_eq!(normalized_to_value(1.5, DataResolution::SevenBit)?, 127);
    assert_eq!(
        normalized_to_value(f64::NAN, DataResolution::FourteenBit),
        Err(CodecError::InvalidNormalizedValue)
    );
    let norm = value_to_normalized(16383, DataResolution::FourteenBit)?;
    assert!((norm - 1.0).abs() < 1e-12);

    let mut codec = NrpnRpnCodec::default();
    let ch0_addr = ParamAddress::new(ParamKind::Nrpn, 0, 10)?;
    let ch1_addr = ParamAddress::new(ParamKind::Rpn, 0, 2)?;
    let _ = codec.encode_value(0, ch0_addr, 300, EncodeOptions::default())?;
    let _ = codec.encode_value(
        1,
        ch1_addr,
        64,
        EncodeOptions {
            resolution: DataResolution::SevenBit,
            ..EncodeOptions::default()
        },
    )?;

    assert_eq!(codec.active_address(0)?, Some(ch0_addr));
    assert_eq!(codec.active_address(1)?, Some(ch1_addr));
    assert_eq!(codec.active_channels().len(), 2);

    codec.reset_channel(0)?;
    assert_eq!(codec.active_address(0)?, None);
    assert_eq!(codec.active_channels().len(), 1);
    codec.reset_all();
    assert!(codec.active_channels().is_empty());
    Ok(())
}

#[test]
fn chinese_error_messages_and_unrelated_cc_ignored() -> Result<(), CodecError> {
    let err = CodecError::NoActiveParameter { channel: 5 };
    assert!(err.to_string().contains("通道"));
    assert!(err.to_string().contains("未选中"));

    let mut codec = NrpnRpnCodec::default();
    let mod_wheel = MidiCcMessage::new(0, 1, 80)?;
    assert_eq!(codec.decode_cc(mod_wheel)?, None);
    assert_eq!(codec.stats().ignored_cc_messages, 1);

    assert_eq!(
        codec.decode_channel_stream(2, &[mod_wheel]),
        Err(CodecError::ChannelMismatch {
            expected: 2,
            actual: 0,
        })
    );
    Ok(())
}
