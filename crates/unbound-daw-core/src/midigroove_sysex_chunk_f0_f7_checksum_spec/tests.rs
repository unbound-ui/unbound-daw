use super::{
    ChecksumMode, ManufacturerCategory, ManufacturerId, RealtimePolicy, RouteDecision, SysExError,
    SysExMessage, SysExReassembler, SysExRouter, compute_checksum, is_realtime_status,
    is_valid_data_byte, pack_8bit_to_7bit, process_stream, unpack_7bit_to_8bit, validate_7bit_data,
    verify_checksum,
};

#[test]
fn manufacturer_id_parse_and_category() -> Result<(), SysExError> {
    let (id_roland, len1) = ManufacturerId::parse(&[0x41, 0x10])?;
    assert_eq!(id_roland, ManufacturerId::OneByte(0x41));
    assert_eq!(len1, 1);
    assert_eq!(id_roland.category(), ManufacturerCategory::Standard);
    assert!(!id_roland.is_universal());
    assert!(!id_roland.is_educational());

    let (id_edu, _) = ManufacturerId::parse(&[0x7D])?;
    assert!(id_edu.is_educational());
    assert_eq!(id_edu.category(), ManufacturerCategory::Educational);

    let (id_uni_nrt, _) = ManufacturerId::parse(&[0x7E])?;
    assert!(id_uni_nrt.is_universal());
    assert_eq!(
        id_uni_nrt.category(),
        ManufacturerCategory::UniversalNonRealtime
    );

    let (id_uni_rt, _) = ManufacturerId::parse(&[0x7F])?;
    assert!(id_uni_rt.is_universal());
    assert_eq!(
        id_uni_rt.category(),
        ManufacturerCategory::UniversalRealtime
    );

    let (id_ext, len3) = ManufacturerId::parse(&[0x00, 0x20, 0x29, 0x02])?;
    assert_eq!(id_ext, ManufacturerId::ThreeByte([0x00, 0x20, 0x29]));
    assert_eq!(len3, 3);
    assert_eq!(id_ext.encoded_len(), 3);
    assert_eq!(id_ext.category(), ManufacturerCategory::Standard);
    Ok(())
}

#[test]
fn manufacturer_id_errors() {
    assert_eq!(
        ManufacturerId::parse(&[]),
        Err(SysExError::TruncatedManufacturerId { available: 0 })
    );
    assert_eq!(
        ManufacturerId::parse(&[0x00, 0x20]),
        Err(SysExError::TruncatedManufacturerId { available: 2 })
    );
    assert_eq!(
        ManufacturerId::parse(&[0x00, 0x00, 0x00]),
        Err(SysExError::ReservedManufacturerZero)
    );
    assert_eq!(
        ManufacturerId::from_one_byte(0x00),
        Err(SysExError::InvalidManufacturerByte { value: 0x00 })
    );
    assert_eq!(
        ManufacturerId::from_one_byte(0x80),
        Err(SysExError::InvalidManufacturerByte { value: 0x80 })
    );
    assert_eq!(
        ManufacturerId::from_three_byte(0x80, 0x01),
        Err(SysExError::InvalidManufacturerByte { value: 0x80 })
    );
}

#[test]
fn validation_and_7bit_packing_roundtrip() -> Result<(), SysExError> {
    assert!(is_valid_data_byte(0x00));
    assert!(is_valid_data_byte(0x7F));
    assert!(!is_valid_data_byte(0x80));
    assert!(is_realtime_status(0xF8));
    assert!(is_realtime_status(0xFF));
    assert!(!is_realtime_status(0xF7));
    assert_eq!(
        validate_7bit_data(&[0x01, 0x82, 0x03]),
        Err(SysExError::InvalidDataByte {
            index: 1,
            value: 0x82
        })
    );

    let samples: [&[u8]; 4] = [
        &[],
        &[0xFF],
        &[0x00, 0x7F, 0x80, 0xFE, 0x55, 0xAA, 0x01],
        &[0x12, 0x99, 0x34, 0xF0, 0xF7, 0x00, 0x7F, 0x81, 0xC3],
    ];
    for raw in samples {
        let packed = pack_8bit_to_7bit(raw);
        validate_7bit_data(&packed)?;
        let unpacked = unpack_7bit_to_8bit(&packed)?;
        assert_eq!(unpacked, raw);
    }
    assert_eq!(
        unpack_7bit_to_8bit(&[0x01]),
        Err(SysExError::TruncatedPackedData)
    );
    Ok(())
}

#[test]
fn checksum_modes_and_verification() -> Result<(), SysExError> {
    let payload = [0x12u8, 0x34, 0x56];
    let roland_cs = compute_checksum(&payload, ChecksumMode::Roland7Bit);
    let mut with_roland = payload.to_vec();
    with_roland.push(roland_cs);
    verify_checksum(&with_roland, ChecksumMode::Roland7Bit)?;

    let xor_cs = compute_checksum(&payload, ChecksumMode::Xor7Bit);
    let mut with_xor = payload.to_vec();
    with_xor.push(xor_cs);
    verify_checksum(&with_xor, ChecksumMode::Xor7Bit)?;

    let sum_cs = compute_checksum(&payload, ChecksumMode::Sum7Bit);
    let mut with_sum = payload.to_vec();
    with_sum.push(sum_cs);
    verify_checksum(&with_sum, ChecksumMode::Sum7Bit)?;

    let bad_cs = (roland_cs + 1) & 0x7F;
    let mut tampered = payload.to_vec();
    tampered.push(bad_cs);
    assert_eq!(
        verify_checksum(&tampered, ChecksumMode::Roland7Bit),
        Err(SysExError::ChecksumMismatch {
            expected: roland_cs,
            actual: bad_cs
        })
    );
    assert_eq!(
        verify_checksum(&[], ChecksumMode::Roland7Bit),
        Err(SysExError::EmptyPayload)
    );
    Ok(())
}

#[test]
fn sysex_encode_decode_with_checksum() -> Result<(), SysExError> {
    let id = ManufacturerId::from_one_byte(0x41)?;
    let msg = SysExMessage::new(id, vec![0x10, 0x42, 0x12, 0x40, 0x00, 0x7F])?;
    let wire = msg.encode();
    assert_eq!(wire.first().copied(), Some(0xF0));
    assert_eq!(wire.last().copied(), Some(0xF7));
    assert_eq!(wire.len(), msg.total_wire_len());
    let decoded = SysExMessage::decode(&wire, 64)?;
    assert_eq!(decoded, msg);

    let wire_cs = msg.encode_with_checksum(ChecksumMode::Roland7Bit);
    let decoded_cs = SysExMessage::decode_with_checksum(&wire_cs, 64, ChecksumMode::Roland7Bit)?;
    assert_eq!(decoded_cs, msg);

    assert_eq!(SysExMessage::decode(&[], 64), Err(SysExError::EmptyInput));
    assert_eq!(
        SysExMessage::decode(&[0x90, 0x41, 0xF7], 64),
        Err(SysExError::MissingStartStatus { actual: 0x90 })
    );
    assert_eq!(
        SysExMessage::decode(&[0xF0, 0x41, 0x01], 64),
        Err(SysExError::MissingEndStatus { actual: 0x01 })
    );
    assert_eq!(
        SysExMessage::decode(&[0xF0, 0x41, 0xF0, 0xF7], 64),
        Err(SysExError::UnexpectedNestedStart { index: 2 })
    );
    assert_eq!(
        SysExMessage::decode(&wire, 2),
        Err(SysExError::PayloadTooLarge { size: 6, limit: 2 })
    );
    Ok(())
}

#[test]
fn chunk_split_and_reassemble_with_realtime() -> Result<(), SysExError> {
    let id = ManufacturerId::from_three_byte(0x00, 0x21)?;
    let msg = SysExMessage::new(id, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06])?;
    assert_eq!(
        msg.split_chunks(0),
        Err(SysExError::InvalidChunkSize { chunk_size: 0 })
    );
    let chunks = msg.split_chunks(3)?;
    let mut reassembler = SysExReassembler::new(32, RealtimePolicy::PassThrough);
    let mut collected = Vec::new();
    let mut realtime = Vec::new();
    for (idx, chunk) in chunks.iter().enumerate() {
        let mut with_rt = chunk.clone();
        if idx == 1 {
            with_rt.insert(1, 0xF8);
        }
        let outcome = reassembler.push_chunk(&with_rt)?;
        collected.extend(outcome.messages);
        realtime.extend(outcome.realtime_bytes);
    }
    assert!(!reassembler.is_in_progress());
    assert_eq!(reassembler.buffered_len(), 0);
    assert_eq!(collected, vec![msg]);
    assert_eq!(realtime, vec![0xF8]);

    let mut strict = SysExReassembler::new(32, RealtimePolicy::Reject);
    assert_eq!(
        strict.push_chunk(&[0xF0, 0xF8]),
        Err(SysExError::InvalidRealtimeInterleave { byte: 0xF8 })
    );
    Ok(())
}

#[test]
fn reassembler_error_resets_state() {
    let mut r = SysExReassembler::new(8, RealtimePolicy::PassThrough);
    assert_eq!(
        r.push_chunk(&[0xF0, 0x41, 0xF0]),
        Err(SysExError::UnexpectedNestedStart { index: 2 })
    );
    assert!(!r.is_in_progress());
    assert_eq!(r.buffered_len(), 0);

    assert_eq!(
        r.push_chunk(&[0xF0, 0x41, 0x99]),
        Err(SysExError::InvalidDataByte {
            index: 2,
            value: 0x99
        })
    );
    assert!(!r.is_in_progress());

    assert_eq!(
        r.push_chunk(&[0xF0, 0x41, 1, 2, 3, 4, 5, 6, 7]),
        Err(SysExError::WireLengthExceeded { size: 9, limit: 8 })
    );
    assert!(!r.is_in_progress());
}

#[test]
fn router_and_process_stream() -> Result<(), SysExError> {
    let roland = ManufacturerId::from_one_byte(0x41)?;
    let yamaha = ManufacturerId::from_one_byte(0x43)?;
    let edu = ManufacturerId::from_one_byte(0x7D)?;
    let korg = ManufacturerId::from_one_byte(0x42)?;

    let mut router = SysExRouter::new();
    assert_eq!(
        router.register_route(roland, "   "),
        Err(SysExError::RouteTargetEmpty)
    );
    router.register_route(roland, "roland-synth")?;
    router.register_category_route(ManufacturerCategory::Educational, "lab-bus")?;
    router.block_manufacturer(yamaha);

    assert_eq!(router.route_count(), 1);
    assert_eq!(router.blocked_count(), 1);
    assert!(router.is_blocked(yamaha));
    assert_eq!(router.targets_sorted().len(), 2);

    let m1 = SysExMessage::new(roland, vec![0x01, 0x02])?;
    let m2 = SysExMessage::new(edu, vec![0x03])?;
    let m3 = SysExMessage::new(yamaha, vec![0x04])?;
    let m4 = SysExMessage::new(korg, vec![0x05])?;

    assert_eq!(
        router.route(&m1),
        RouteDecision::Matched {
            target: "roland-synth".to_string(),
            via_category: false
        }
    );
    assert_eq!(
        router.route(&m2),
        RouteDecision::Matched {
            target: "lab-bus".to_string(),
            via_category: true
        }
    );
    assert_eq!(
        router.route(&m3),
        RouteDecision::Blocked {
            manufacturer: yamaha
        }
    );
    assert_eq!(
        router.route(&m4),
        RouteDecision::Unmatched { manufacturer: korg }
    );

    let mut stream = Vec::new();
    stream.extend(m1.encode());
    stream.push(0xF8);
    stream.extend(m2.encode());
    stream.extend(m3.encode());
    stream.extend(m4.encode());
    let mid = stream.len() / 2;
    let report = process_stream(
        &[&stream[..mid], &stream[mid..]],
        64,
        RealtimePolicy::PassThrough,
        &router,
    )?;
    assert_eq!(report.messages.len(), 4);
    assert_eq!(report.realtime_count, 1);
    assert_eq!(report.blocked_count, 1);
    assert_eq!(report.unmatched_count, 1);
    assert_eq!(report.routed_counts.get("roland-synth").copied(), Some(1));
    assert_eq!(report.routed_counts.get("lab-bus").copied(), Some(1));
    assert_eq!(
        report.total_wire_bytes,
        m1.total_wire_len() + m2.total_wire_len() + m3.total_wire_len() + m4.total_wire_len()
    );

    assert!(router.unblock_manufacturer(yamaha));
    assert!(!router.is_blocked(yamaha));
    Ok(())
}

#[test]
fn chinese_error_display() {
    let err = SysExError::ChecksumMismatch {
        expected: 0x10,
        actual: 0x20,
    };
    let text = err.to_string();
    assert!(text.contains("校验和不匹配"));
    assert!(text.contains("0x10"));
    assert!(text.contains("0x20"));
}
