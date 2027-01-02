use super::*;

#[test]
fn validates_device_id_boundaries() {
    assert_eq!(validate_device_id(0x00), Ok(DeviceIdKind::Individual(0x00)));
    assert_eq!(validate_device_id(0x7E), Ok(DeviceIdKind::Individual(0x7E)));
    assert_eq!(validate_device_id(0x7F), Ok(DeviceIdKind::Broadcast));
    assert_eq!(
        validate_device_id(0x80),
        Err(RealtimeSpecError::InvalidDeviceId { actual: 0x80 })
    );
    assert_eq!(
        validate_device_id(0xFF),
        Err(RealtimeSpecError::InvalidDeviceId { actual: 0xFF })
    );
}

#[test]
fn parses_and_roundtrips_master_volume() {
    let spec = RealtimeValidationSpec::default();
    let frame = [0xF0, 0x7F, 0x7F, 0x04, 0x01, 0x20, 0x60, 0xF7];
    let msg = parse_realtime_sysex(&frame, &spec);
    assert!(msg.is_ok());
    let Ok(parsed) = msg else {
        return;
    };
    assert_eq!(parsed.device_id, DeviceIdKind::Broadcast);
    assert_eq!(parsed.sub_id_1, RealtimeSubId1::DeviceControl);
    assert_eq!(parsed.sub_id_2, Some(0x01));
    assert_eq!(parsed.payload, vec![0x20, 0x60]);
    assert_eq!(
        classify_sub_id_2(parsed.sub_id_1, parsed.sub_id_2),
        SubId2Category::Standard("主音量")
    );
    assert_eq!(encode_realtime_sysex(&parsed, &spec), Ok(frame.to_vec()));
}

#[test]
fn parses_mmc_command_without_sub_id_2() {
    let spec = RealtimeValidationSpec::default();
    let frame = [0xF0, 0x7F, 0x03, 0x06, 0x02, 0xF7];
    let msg = parse_realtime_sysex(&frame, &spec);
    assert!(msg.is_ok());
    let Ok(parsed) = msg else {
        return;
    };
    assert_eq!(parsed.device_id, DeviceIdKind::Individual(0x03));
    assert_eq!(parsed.sub_id_1, RealtimeSubId1::MidiMachineControlCommands);
    assert_eq!(parsed.sub_id_2, None);
    assert_eq!(parsed.payload, vec![0x02]);
    assert_eq!(
        classify_sub_id_2(parsed.sub_id_1, parsed.sub_id_2),
        SubId2Category::NotApplicable
    );
}

#[test]
fn rejects_framing_and_7bit_violations() {
    let spec = RealtimeValidationSpec::default();
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x01, 0xF7], &spec),
        Err(RealtimeSpecError::FrameTooShort {
            actual: 4,
            min_expected: 5,
        })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF1, 0x7F, 0x01, 0x06, 0xF7], &spec),
        Err(RealtimeSpecError::InvalidStartByte { actual: 0xF1 })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x01, 0x06, 0xF8], &spec),
        Err(RealtimeSpecError::InvalidEndByte { actual: 0xF8 })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7E, 0x01, 0x06, 0xF7], &spec),
        Err(RealtimeSpecError::InvalidUniversalId { actual: 0x7E })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x01, 0x04, 0xF7], &spec),
        Err(RealtimeSpecError::MissingSubId2 { sub_id_1: 0x04 })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x01, 0x04, 0x80, 0xF7], &spec),
        Err(RealtimeSpecError::InvalidSubId2 { actual: 0x80 })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x01, 0x04, 0x01, 0x10, 0x81, 0xF7], &spec),
        Err(RealtimeSpecError::DataByteOutOfRange {
            index: 1,
            value: 0x81,
        })
    );
}

#[test]
fn enforces_policy_constraints() {
    let mut allowed = BTreeSet::new();
    allowed.insert(0x04);
    let spec = RealtimeValidationSpec {
        max_payload_len: 2,
        allow_unknown_sub_id_1: false,
        require_non_empty_payload: true,
        allowed_sub_ids: allowed,
    };
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x7F, 0x06, 0x02, 0xF7], &spec),
        Err(RealtimeSpecError::DisallowedSubId1 { sub_id_1: 0x06 })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x7F, 0x7D, 0x01, 0xF7], &spec),
        Err(RealtimeSpecError::DisallowedSubId1 { sub_id_1: 0x7D })
    );
    assert_eq!(
        parse_realtime_sysex(&[0xF0, 0x7F, 0x7F, 0x04, 0x01, 0xF7], &spec),
        Err(RealtimeSpecError::UnexpectedEmptyPayload)
    );
    assert_eq!(
        parse_realtime_sysex(
            &[0xF0, 0x7F, 0x7F, 0x04, 0x01, 0x01, 0x02, 0x03, 0xF7],
            &spec
        ),
        Err(RealtimeSpecError::PayloadTooLarge {
            actual: 3,
            max_allowed: 2,
        })
    );
}

#[test]
fn summarizes_frame_batch_and_chinese_errors() {
    let spec = RealtimeValidationSpec::default();
    let f1: &[u8] = &[0xF0, 0x7F, 0x7F, 0x04, 0x01, 0x10, 0x20, 0xF7];
    let f2: &[u8] = &[0xF0, 0x7F, 0x02, 0x06, 0x01, 0xF7];
    let f3: &[u8] = &[0xF0, 0x7F, 0x7F, 0x04, 0x01, 0x80, 0xF7];
    let summary = summarize_realtime_frames(&[f1, f2, f3], &spec);
    assert_eq!(summary.total_frames, 3);
    assert_eq!(summary.valid_frames, 2);
    assert_eq!(summary.broadcast_frames, 1);
    assert_eq!(summary.counts_by_sub_id_1.get(&0x04), Some(&1));
    assert_eq!(summary.counts_by_sub_id_1.get(&0x06), Some(&1));
    assert_eq!(summary.error_counts.get("data_byte_out_of_range"), Some(&1));

    let err_text = RealtimeSpecError::InvalidUniversalId { actual: 0x7E }.to_string();
    assert!(err_text.contains("通用实时厂商标识非法"));
}
