use super::*;

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn make_tags(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| String::from(*s)).collect()
}

#[test]
fn manufacturer_id_one_byte_and_universal() -> Result<(), SysexLibrarianError> {
    let roland = ManufacturerId::from_one_byte(0x41)?;
    assert_eq!(roland, ManufacturerId::OneByte(0x41));
    assert_eq!(roland.encode(), vec![0x41]);
    assert_eq!(roland.encoded_len(), 1);
    assert_eq!(roland.label(), "Roland");

    assert_eq!(ManufacturerId::from_one_byte(0x43)?.label(), "Yamaha");
    assert_eq!(ManufacturerId::from_one_byte(0x42)?.label(), "Korg");
    assert_eq!(ManufacturerId::from_one_byte(0x01)?.label(), "Sequential");
    assert_eq!(ManufacturerId::from_one_byte(0x04)?.label(), "Moog");
    assert!(
        ManufacturerId::from_one_byte(0x2A)?
            .label()
            .contains("0x2A")
    );

    let nrt = ManufacturerId::from_one_byte(0x7E)?;
    assert_eq!(nrt, ManufacturerId::UniversalNonRealTime);
    assert_eq!(nrt.encode(), vec![0x7E]);

    let rt = ManufacturerId::from_one_byte(0x7F)?;
    assert_eq!(rt, ManufacturerId::UniversalRealTime);
    assert_eq!(rt.encode(), vec![0x7F]);
    Ok(())
}

#[test]
fn manufacturer_id_three_byte_and_errors() -> Result<(), SysexLibrarianError> {
    let ext = ManufacturerId::from_three_bytes([0x00, 0x20, 0x33])?;
    assert_eq!(ext.encode(), vec![0x00, 0x20, 0x33]);
    assert_eq!(ext.encoded_len(), 3);
    assert!(has_cjk(&ext.label()));

    let (parsed, consumed) = ManufacturerId::parse(&[0x00, 0x20, 0x33, 0x01])?;
    assert_eq!(parsed, ext);
    assert_eq!(consumed, 3);

    let (parsed_one, consumed_one) = ManufacturerId::parse(&[0x41, 0x10])?;
    assert_eq!(parsed_one, ManufacturerId::OneByte(0x41));
    assert_eq!(consumed_one, 1);

    assert!(ManufacturerId::from_one_byte(0x00).is_err());
    assert!(ManufacturerId::from_one_byte(0x80).is_err());
    assert!(ManufacturerId::from_three_bytes([0x01, 0x20, 0x33]).is_err());
    assert!(ManufacturerId::from_three_bytes([0x00, 0x80, 0x33]).is_err());
    assert!(ManufacturerId::from_three_bytes([0x00, 0x00, 0x00]).is_err());
    assert!(ManufacturerId::parse(&[]).is_err());
    assert!(ManufacturerId::parse(&[0x00, 0x20]).is_err());
    Ok(())
}

#[test]
fn checksum_algorithms_and_tamper_detection() -> Result<(), SysexLibrarianError> {
    let data = [0x41u8, 0x10, 0x42, 0x12, 0x40, 0x00, 0x7F, 0x00];
    let algorithms = [
        ChecksumAlgorithm::None,
        ChecksumAlgorithm::RolandSevenBit,
        ChecksumAlgorithm::YamahaTwosComplement,
        ChecksumAlgorithm::XorSevenBit,
        ChecksumAlgorithm::SumMod128,
        ChecksumAlgorithm::KorgMod128Complement,
        ChecksumAlgorithm::AdditiveCrc7,
        ChecksumAlgorithm::Fletcher7,
    ];

    for alg in algorithms {
        assert!(has_cjk(alg.label()));
        let sum = compute_checksum(alg, &data);
        assert!(sum < 0x80);
        verify_checksum(alg, &data, sum)?;
        if alg != ChecksumAlgorithm::None {
            assert!(verify_checksum(alg, &data, (sum + 1) & 0x7F).is_err());
            assert!(verify_checksum(alg, &data, 0x80).is_err());
        }
    }

    assert_eq!(ChecksumAlgorithm::None.checksum_byte_len(), 0);
    assert_eq!(ChecksumAlgorithm::RolandSevenBit.checksum_byte_len(), 1);
    assert_eq!(ChecksumAlgorithm::Fletcher7.checksum_byte_len(), 2);
    assert!(ChecksumAlgorithm::Fletcher7.is_pair());
    assert!(!ChecksumAlgorithm::SumMod128.is_pair());

    let pair = compute_fletcher7_pair(&data);
    assert!(pair[0] < 0x80 && pair[1] < 0x80);
    verify_fletcher7_pair(&data, pair)?;
    assert!(verify_fletcher7_pair(&data, [(pair[0] + 1) & 0x7F, pair[1]]).is_err());
    assert!(verify_fletcher7_pair(&data, [0x80, pair[1]]).is_err());

    assert_eq!(
        compute_checksum(ChecksumAlgorithm::RolandSevenBit, &[0x40, 0x40]),
        0
    );
    assert_eq!(
        compute_checksum(ChecksumAlgorithm::YamahaTwosComplement, &[0x40, 0x40]),
        0
    );

    let spec = ChecksumSpec::new(
        ChecksumAlgorithm::Fletcher7,
        ChecksumRange {
            start_offset: 1,
            tail_exclude: 1,
        },
    );
    let chk = spec.compute_bytes(&data)?;
    assert_eq!(chk.len(), 2);
    spec.verify_bytes(&data, &chk)?;
    assert!(spec.verify_bytes(&data, &[0x00]).is_err());

    let none_spec = ChecksumSpec::new(ChecksumAlgorithm::None, ChecksumRange::full());
    assert!(none_spec.compute_bytes(&data)?.is_empty());
    none_spec.verify_bytes(&data, &[])?;
    assert!(none_spec.verify_bytes(&data, &[0x00]).is_err());

    assert!(
        ChecksumRange {
            start_offset: 10,
            tail_exclude: 0
        }
        .slice(&data)
        .is_err()
    );
    assert!(
        ChecksumRange {
            start_offset: 0,
            tail_exclude: 100
        }
        .slice(&data)
        .is_err()
    );
    assert!(
        ChecksumRange {
            start_offset: 5,
            tail_exclude: 5
        }
        .slice(&data)
        .is_err()
    );
    Ok(())
}

#[test]
fn seven_bit_packing_round_trips() -> Result<(), SysexLibrarianError> {
    let all_bytes: Vec<u8> = (0u8..=255).collect();
    let seven_bit_only: Vec<u8> = (0u8..=127).collect();

    assert_eq!(
        SevenBitPacking::RawSevenBit.encode(&seven_bit_only)?,
        seven_bit_only
    );
    assert_eq!(
        SevenBitPacking::RawSevenBit.decode(&seven_bit_only)?,
        seven_bit_only
    );
    assert!(SevenBitPacking::RawSevenBit.encode(&[0x7F, 0x80]).is_err());
    assert_eq!(clamp_seven_bit(&[0xFF, 0x80, 0x45]), vec![0x7F, 0x00, 0x45]);

    for packing in [
        SevenBitPacking::MidiPack7to8,
        SevenBitPacking::NibbleHighLow,
        SevenBitPacking::NibbleLowHigh,
    ] {
        assert!(has_cjk(packing.label()));
        for sample_len in [0usize, 1, 6, 7, 8, 13, 14, 15, 256] {
            let input = &all_bytes[..sample_len.min(all_bytes.len())];
            let encoded = packing.encode(input)?;
            assert_eq!(encoded.len(), packing.encoded_len(input.len()));
            validate_seven_bit(&encoded)?;
            assert_eq!(packing.decode(&encoded)?, input);
        }
    }

    assert!(decode_midi_pack_7to8(&[0x00]).is_err());
    assert!(decode_nibbles(&[0x01, 0x02, 0x03], true).is_err());
    assert!(decode_nibbles(&[0x10, 0x02], true).is_err());
    assert!(decode_nibbles(&[0x01, 0x20], false).is_err());
    Ok(())
}

#[test]
fn sysex_frame_and_stream_decoder() -> Result<(), SysexLibrarianError> {
    let frame = SysexFrame::new(ManufacturerId::OneByte(0x41), vec![0x10, 0x42, 0x12, 0x00])?;
    let wire = frame.encode()?;
    assert_eq!(wire.len(), frame.wire_len());
    assert_eq!(SysexFrame::parse(&wire, 128)?, frame);

    assert!(SysexFrame::parse(&[], 128).is_err());
    assert!(SysexFrame::parse(&[0x41, 0x00, 0xF7], 128).is_err());
    assert!(SysexFrame::parse(&[0xF0, 0x41, 0x00], 128).is_err());
    assert!(SysexFrame::parse(&[0xF0, 0xF7], 128).is_err());
    assert!(SysexFrame::parse(&[0xF0, 0x41, 0x80, 0xF7], 128).is_err());
    assert!(SysexFrame::parse(&[0xF0, 0x41, 0xF0, 0xF7], 128).is_err());
    assert!(SysexFrame::parse(&wire, 4).is_err());

    let mut decoder = SysexStreamDecoder::new(64);
    assert_eq!(decoder.state(), SysexDecoderState::Idle);
    let mut stream = Vec::new();
    stream.push(0xFE);
    stream.extend_from_slice(&wire[..2]);
    stream.push(0xF8);
    stream.extend_from_slice(&wire[2..]);
    stream.push(0xF7);
    let (frames, errors) = decoder.push_slice(&stream);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0], frame);
    assert_eq!(errors.len(), 1);
    let stats = decoder.stats();
    assert_eq!(stats.frames_completed, 1);
    assert_eq!(stats.realtime_bytes_skipped, 2);
    assert_eq!(stats.protocol_errors, 1);
    assert_eq!(stats.peak_frame_bytes, wire.len());

    let mut recovery = vec![0xF0, 0x41, 0x10];
    recovery.extend_from_slice(&wire);
    let (rec_frames, rec_errors) = decoder.push_slice(&recovery);
    assert_eq!(rec_frames.len(), 1);
    assert_eq!(rec_errors.len(), 1);

    let (_, bad_errs) = decoder.push_slice(&[0xF0, 0x41, 0x90, 0xF7]);
    assert_eq!(bad_errs.len(), 2);

    let mut tiny = SysexStreamDecoder::new(4);
    let (_, tiny_errs) = tiny.push_slice(&[0xF0, 0x41, 0x10, 0x20, 0xF7]);
    assert!(!tiny_errs.is_empty());
    tiny.reset();
    assert_eq!(tiny.state(), SysexDecoderState::Idle);
    Ok(())
}

#[test]
fn universal_identity_and_handshake_state_machine() -> Result<(), SysexLibrarianError> {
    let req = UniversalIdentityReply::build_inquiry_request(0x7F)?;
    assert_eq!(req.encode()?, vec![0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7]);

    let reply = UniversalIdentityReply {
        device_id: 0x00,
        manufacturer: ManufacturerId::OneByte(0x43),
        family_code: 0x0123,
        model_code: 0x0456,
        firmware_version: [1, 2, 3, 4],
    };
    let reply_frame = reply.to_frame()?;
    let decoded = UniversalIdentityReply::parse_frame(&reply_frame)?;
    assert_eq!(decoded, reply);
    assert_eq!(decoded.firmware_label(), "1.2.3.4");
    validate_channel(0)?;
    validate_channel(15)?;
    assert!(validate_channel(16).is_err());
    assert!(validate_device_id(0x80).is_err());

    let mut sm = HandshakeStateMachine::default();
    assert_eq!(sm.state(), HandshakeState::Idle);
    assert!(sm.accept_identity().is_err());
    sm.begin_inquiry();
    assert_eq!(sm.state(), HandshakeState::AwaitingIdentity);
    sm.accept_identity()?;
    assert_eq!(sm.state(), HandshakeState::ReadyForDump);
    sm.begin_transfer()?;
    assert_eq!(sm.state(), HandshakeState::Transferring);

    let ack = HandshakePacket::new(0, HandshakeKind::Ack, 1)?;
    assert_eq!(HandshakePacket::parse_frame(&ack.to_frame()?)?, ack);
    sm.on_packet(ack)?;
    assert_eq!(sm.last_packet_number(), 1);

    sm.on_packet(HandshakePacket::new(0, HandshakeKind::Wait, 1)?)?;
    assert_eq!(sm.state(), HandshakeState::WaitingRemote);
    assert_eq!(sm.wait_count(), 1);

    sm.on_packet(HandshakePacket::new(0, HandshakeKind::Nak, 2)?)?;
    assert_eq!(sm.state(), HandshakeState::Transferring);
    assert_eq!(sm.nak_count(), 1);

    sm.on_packet(HandshakePacket::new(0, HandshakeKind::Eof, 3)?)?;
    assert_eq!(sm.state(), HandshakeState::Completed);
    assert!(sm.on_packet(ack).is_err());

    sm.mark_timeout();
    assert_eq!(sm.state(), HandshakeState::TimedOut);
    sm.reset();
    assert_eq!(sm.state(), HandshakeState::Idle);

    sm.begin_inquiry();
    sm.on_packet(HandshakePacket::new(0, HandshakeKind::Cancel, 0)?)?;
    assert_eq!(sm.state(), HandshakeState::Aborted);
    assert!(HandshakePacket::new(0, HandshakeKind::Ack, 0x80).is_err());
    Ok(())
}

#[test]
fn profiles_pacing_schedule_and_reassembly() -> Result<(), SysexLibrarianError> {
    let profiles = [
        roland_classic_profile(),
        yamaha_fm_profile(),
        korg_poly_profile(),
        sequential_analog_profile(),
        moog_mono_profile(),
        extended_mma_profile([0x00, 0x01, 0x55])?,
    ];
    for p in &profiles {
        p.validate()?;
        assert!(has_cjk(&p.name));
    }
    assert!(extended_mma_profile([0x01, 0x02, 0x03]).is_err());

    let reply = UniversalIdentityReply {
        device_id: 0,
        manufacturer: ManufacturerId::OneByte(0x42),
        family_code: 1,
        model_code: 2,
        firmware_version: [1, 0, 0, 0],
    };
    let profile = korg_poly_profile();
    assert!(profile.is_compatible_with(&reply));
    assert!(!moog_mono_profile().is_compatible_with(&reply));

    let din = PacingPolicy::standard_din(64, 20)?;
    assert_eq!(din.wire_tx_duration_us(10), 3_200);
    assert!(din.rate_cap_gap_ms(100) >= 20);
    let usb = PacingPolicy::usb_midi_fast(128, 2)?;
    assert!(usb.wire_tx_duration_us(100) < din.wire_tx_duration_us(100));

    assert_eq!(RetryBackoff::Fixed(50).delay_ms(3), 50);
    assert_eq!(RetryBackoff::Linear(40, 20).delay_ms(3), 100);
    assert_eq!(RetryBackoff::Exponential(100, 350).delay_ms(2), 350);

    let payload: Vec<u8> = (0u16..200).map(|i| (i & 0xFF) as u8).collect();
    let schedule = build_transfer_schedule(&profile, 0, &payload, &din, 1_000)?;
    assert_eq!(schedule.packet_count(), 4);
    assert!(schedule.total_wire_bytes > payload.len());
    assert!(schedule.total_elapsed_ms > 0);
    assert!(schedule.effective_bytes_per_sec > 0);
    assert!(schedule.packets[1].earliest_send_ms > schedule.packets[0].earliest_send_ms);

    let mut reasm = ReassemblyBuffer::new(
        schedule.packet_count() as u32,
        profile.checksum,
        profile.packing,
    )?;
    assert!(!reasm.is_complete());
    assert_eq!(reasm.missing_packets().len(), 4);

    for idx in [2usize, 0, 3, 2, 1] {
        let pkt = &schedule.packets[idx];
        let done =
            reasm.insert_packet(pkt.packet_number, &pkt.packed_chunk, &pkt.checksum_bytes)?;
        if idx == 1 {
            assert!(done);
        }
    }
    assert_eq!(reasm.duplicates_ignored(), 1);
    assert_eq!(reasm.assemble()?, payload);

    let mut conflict = ReassemblyBuffer::new(2, profile.checksum, profile.packing)?;
    conflict.insert_packet(
        0,
        &schedule.packets[0].packed_chunk,
        &schedule.packets[0].checksum_bytes,
    )?;
    assert!(
        conflict
            .insert_packet(
                0,
                &schedule.packets[1].packed_chunk,
                &schedule.packets[1].checksum_bytes
            )
            .is_err()
    );
    assert!(conflict.assemble().is_err());
    assert!(ReassemblyBuffer::new(0, profile.checksum, profile.packing).is_err());
    Ok(())
}

#[test]
fn patch_bank_crud_and_diff_logic() -> Result<(), SysexLibrarianError> {
    let spec = ChecksumSpec::new(ChecksumAlgorithm::RolandSevenBit, ChecksumRange::full());
    let mut local = PatchBank::new("A", 8)?;
    assert!(local.is_empty());

    let p0 = PatchRecord::new(
        0,
        "Warm Lead",
        PatchCategory::Lead,
        make_tags(&["analog", "mono"]),
        vec![0x10, 0x20, 0x30],
        spec,
    )?;
    p0.verify_integrity()?;
    local.insert(p0)?;
    assert!(
        local
            .insert(PatchRecord::new(
                0,
                "Dup",
                PatchCategory::Lead,
                BTreeSet::new(),
                vec![1],
                spec
            )?)
            .is_err()
    );

    let rev = local.upsert(PatchRecord::new(
        0,
        "Warm Lead",
        PatchCategory::Lead,
        make_tags(&["analog"]),
        vec![0x11, 0x22, 0x33],
        spec,
    )?)?;
    assert_eq!(rev, 2);

    let p3 = PatchRecord::new(
        3,
        "Deep Bass",
        PatchCategory::Bass,
        make_tags(&["sub"]),
        vec![0x01, 0x02, 0x03],
        spec,
    )?;
    local.insert(p3)?;
    assert_eq!(local.find_by_name("bass").len(), 1);
    assert_eq!(local.filter_by_category(PatchCategory::Lead).len(), 1);
    assert_eq!(local.filter_by_tag("sub").len(), 1);
    assert_ne!(local.bank_fingerprint(), 0);

    let mut remote = PatchBank::new("A", 8)?;
    remote.insert(PatchRecord::new(
        3,
        "Deep Bass",
        PatchCategory::Bass,
        make_tags(&["sub"]),
        vec![0x01, 0x02, 0x03],
        spec,
    )?)?;
    remote.insert(PatchRecord::new(
        5,
        "Old Pad",
        PatchCategory::Pad,
        BTreeSet::new(),
        vec![0x05],
        spec,
    )?)?;

    let diff = diff_banks(&local, &remote)?;
    assert_eq!(diff.added_count, 1);
    assert_eq!(diff.removed_count, 1);
    assert_eq!(diff.identical_count, 1);
    assert_eq!(diff.modified_count, 0);
    assert_eq!(diff.slots_to_push(), vec![0]);
    assert!(diff.unchanged_ratio() > 0.3 && diff.unchanged_ratio() < 0.35);

    local.swap(0, 6)?;
    assert!(local.get(6).is_some());
    assert!(local.get(0).is_none());
    assert_eq!(local.compact(), 2);
    assert!(local.get(0).is_some());
    assert!(local.get(1).is_some());

    let removed = local.remove(0)?;
    assert_eq!(removed.name, "Deep Bass");
    assert!(local.remove(0).is_err());

    let wrong_cap = PatchBank::new("B", 4)?;
    assert!(diff_banks(&local, &wrong_cap).is_err());
    Ok(())
}

#[test]
fn error_messages_and_labels_are_simplified_chinese() {
    let errors = [
        SysexLibrarianError::EmptyFrame,
        SysexLibrarianError::MissingStartByte(0x00),
        SysexLibrarianError::MissingEndByte(0x00),
        SysexLibrarianError::NonDataByteInPayload(2, 0x80),
        SysexLibrarianError::FrameTooShort(2, 3),
        SysexLibrarianError::FrameTooLarge(99, 10),
        SysexLibrarianError::NestedStartByte(3),
        SysexLibrarianError::UnexpectedEndByte,
        SysexLibrarianError::ChecksumMismatch(ChecksumAlgorithm::RolandSevenBit, 1, 2),
        SysexLibrarianError::BankFull(8),
        SysexLibrarianError::PatchNotFound(1),
    ];
    for err in errors {
        assert!(has_cjk(&err.to_string()));
    }
    assert!(has_cjk(PatchCategory::Lead.label()));
    assert!(has_cjk(HandshakeKind::Ack.label()));
    assert!(has_cjk(HandshakeState::Completed.label()));
    assert!(has_cjk(&fnv1a_64(b"test").to_string()) || has_cjk(ChecksumAlgorithm::None.label()));
}
