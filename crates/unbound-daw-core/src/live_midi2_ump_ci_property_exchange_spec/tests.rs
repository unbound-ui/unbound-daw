use super::*;

fn sample_identity() -> DeviceIdentity {
    DeviceIdentity {
        manufacturer_id: [0x00, 0x20, 0x33],
        device_family: 0x0102,
        device_model: 0x0304,
        software_revision: 0x0001_0000,
    }
}

fn sample_capabilities() -> CiCapabilities {
    CiCapabilities {
        supports_profile_configuration: true,
        supports_property_exchange: true,
        supports_process_inquiry: false,
        max_sysex_size: 4096,
    }
}

#[test]
fn ump_header_and_packet_sizes_roundtrip() {
    let hdr = match UmpHeader::new(UmpMessageType::Midi2ChannelVoice, 3, 0x9, 5) {
        Ok(h) => h,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let w0 = hdr.encode_word0(60, 0x02);
    let (decoded, b1, b2) = UmpHeader::decode_word0(w0);
    assert_eq!(decoded, hdr);
    assert_eq!(b1, 60);
    assert_eq!(b2, 0x02);

    let p32 = UmpPacket::Word32([0x2090_3C7F]);
    let p64 = UmpPacket::Word64([w0, 0xABCD_1234]);
    let p96 = UmpPacket::Word96([0xB000_0001, 2, 3]);
    let p128 = UmpPacket::Word128([0x5010_0001, 2, 3, 4]);

    assert_eq!(UmpPacket::decode_words(&p32.encode_words()), Ok(p32));
    assert_eq!(UmpPacket::decode_words(&p64.encode_words()), Ok(p64));
    assert_eq!(UmpPacket::decode_words(&p96.encode_words()), Ok(p96));
    assert_eq!(UmpPacket::decode_words(&p128.encode_words()), Ok(p128));
    assert_eq!(p64.header(), hdr);
    assert_eq!(p128.word_count(), 4);
    assert!(UmpPacket::decode_words(&[]).is_err());
    assert!(UmpPacket::decode_words(&[w0]).is_err());
}

#[test]
fn midi2_high_res_channel_voice_roundtrip() {
    let messages = [
        Midi2ChannelVoiceMessage::NoteOn {
            group: 1,
            channel: 2,
            note: 64,
            velocity: 0xC123,
            attribute_type: 0x01,
            attribute_data: 0x0456,
        },
        Midi2ChannelVoiceMessage::NoteOff {
            group: 1,
            channel: 2,
            note: 64,
            velocity: 0x1000,
            attribute_type: 0,
            attribute_data: 0,
        },
        Midi2ChannelVoiceMessage::ControlChange {
            group: 0,
            channel: 7,
            index: 74,
            value: 0x89AB_CDEF,
        },
        Midi2ChannelVoiceMessage::PitchBend {
            group: 2,
            channel: 15,
            value: 0x9000_1234,
        },
        Midi2ChannelVoiceMessage::PerNotePitchBend {
            group: 2,
            channel: 15,
            note: 72,
            value: 0x7FFF_0001,
        },
        Midi2ChannelVoiceMessage::ChannelPressure {
            group: 0,
            channel: 0,
            value: 0x5555_AAAA,
        },
        Midi2ChannelVoiceMessage::PolyPressure {
            group: 0,
            channel: 1,
            note: 48,
            value: 0x1234_5678,
        },
        Midi2ChannelVoiceMessage::ProgramChange {
            group: 3,
            channel: 4,
            program: 12,
            bank_valid: true,
            bank_msb: 1,
            bank_lsb: 33,
        },
    ];

    for msg in messages {
        let pkt = match msg.encode() {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "编码失败: {e}");
                return;
            }
        };
        let dec = match Midi2ChannelVoiceMessage::decode(&pkt) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "解码失败: {e}");
                return;
            }
        };
        assert_eq!(dec, msg);
    }

    assert_eq!(scale_7bit_to_32bit(0), 0);
    assert_eq!(scale_7bit_to_32bit(0x7F), u32::MAX);
    assert_eq!(scale_32bit_to_7bit(scale_7bit_to_32bit(64)), 64);
    assert_eq!(scale_16bit_to_7bit(scale_7bit_to_16bit(100)), 100);
    assert_eq!(scale_14bit_to_32bit(0x3FFF), u32::MAX);
}

#[test]
fn midi_ci_discovery_profile_and_muid_conflict() {
    let local_muid = match Muid::new(0x0001_0001) {
        Ok(m) => m,
        Err(_) => return,
    };
    let peer_muid = match Muid::new(0x0002_0002) {
        Ok(m) => m,
        Err(_) => return,
    };
    let profile = ProfileId([0x7E, 0x00, 0x01, 0x00, 0x01]);

    let mut engine = CiEngine::new(
        local_muid,
        sample_identity(),
        sample_capabilities(),
        500,
        4096,
        true,
    );
    assert!(Muid::broadcast().is_broadcast());
    assert!(Muid::new(0x1000_0000).is_err());
    assert_eq!(
        CiSubId2::from_byte(CiSubId2::Discovery.to_byte()),
        CiSubId2::Discovery
    );
    assert_eq!(
        CiSubId2::from_byte(CiSubId2::PeGetDataReply.to_byte()),
        CiSubId2::PeGetDataReply
    );

    assert!(engine.begin_discovery().is_ok());
    assert_eq!(engine.session_state(), CiSessionState::Discovering);
    assert!(engine.begin_discovery().is_err());

    let conflict_res =
        engine.handle_discovery_reply(local_muid, sample_identity(), sample_capabilities(), 10);
    assert!(matches!(
        conflict_res,
        Err(Midi2SpecError::MuidConflict { .. })
    ));
    assert_eq!(engine.conflicts().len(), 1);

    assert!(
        engine
            .handle_discovery_reply(peer_muid, sample_identity(), sample_capabilities(), 20)
            .is_ok()
    );
    assert!(
        engine
            .handle_capabilities_reply(peer_muid, sample_capabilities(), 30)
            .is_ok()
    );
    assert_eq!(
        engine.session_state(),
        CiSessionState::CapabilitiesNegotiated
    );

    engine.register_local_profile(profile);
    assert!(
        engine
            .set_peer_profile_enabled(peer_muid, profile, true, 40)
            .is_ok()
    );
    assert!(engine.is_peer_profile_enabled(peer_muid, profile));
    assert!(
        engine
            .set_peer_profile_enabled(peer_muid, profile, false, 50)
            .is_ok()
    );
    assert!(!engine.is_peer_profile_enabled(peer_muid, profile));
    assert!(engine.peer(peer_muid).is_some());
    assert_eq!(engine.local_muid(), local_muid);
    assert_eq!(engine.local_identity(), sample_identity());
    assert_eq!(engine.local_capabilities(), sample_capabilities());

    engine.invalidate_muid(peer_muid, 60);
    assert_eq!(
        engine.peer(peer_muid).map(|p| p.state),
        Some(CiSessionState::Invalidated)
    );
    let report = engine.diagnostic_report();
    assert!(report.has_errors());
    assert!(report.summary_text().contains("MUID 冲突=1"));
}

#[test]
fn property_exchange_chunk_reassembly_and_anomalies() {
    let local_muid = match Muid::new(0x0010_0001) {
        Ok(m) => m,
        Err(_) => return,
    };
    let peer_muid = match Muid::new(0x0010_0002) {
        Ok(m) => m,
        Err(_) => return,
    };
    let header = br#"{"resource":"ChannelList","status":200}"#;
    let body = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let chunks = match split_pe_into_chunks(
        7,
        PeCommand::GetReply,
        peer_muid,
        local_muid,
        header,
        body,
        10,
        100,
    ) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "分片失败: {e}");
            return;
        }
    };
    assert_eq!(chunks.len(), 3);

    let mut strict_engine = CiEngine::new(
        local_muid,
        sample_identity(),
        sample_capabilities(),
        200,
        1024,
        true,
    );
    let ooo = strict_engine.ingest_pe_chunk(chunks[1].clone());
    assert!(matches!(ooo, Err(Midi2SpecError::OutOfOrderChunk { .. })));

    let first = strict_engine.ingest_pe_chunk(chunks[0].clone());
    assert!(matches!(first, Ok(None)));
    let dup = strict_engine.ingest_pe_chunk(chunks[0].clone());
    assert!(matches!(dup, Err(Midi2SpecError::DuplicateChunk { .. })));

    let second = strict_engine.ingest_pe_chunk(chunks[1].clone());
    assert!(matches!(second, Ok(None)));
    let third = strict_engine.ingest_pe_chunk(chunks[2].clone());
    let assembled = match third {
        Ok(Some(msg)) => msg,
        other => {
            assert!(false, "重组结果异常: {other:?}");
            return;
        }
    };
    assert_eq!(assembled.request_id, 7);
    assert_eq!(assembled.body_bytes, body);
    assert_eq!(assembled.total_chunks, 3);
    assert!(assembled.header_text.contains("ChannelList"));

    let mut timeout_chunk = chunks[0].clone();
    timeout_chunk.request_id = 9;
    timeout_chunk.timestamp_ms = 1000;
    assert!(matches!(
        strict_engine.ingest_pe_chunk(timeout_chunk),
        Ok(None)
    ));
    let expired = strict_engine.sweep_pe_timeouts(1500);
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].request_id, 9);

    let bad_hdr = validate_pe_header_json(br#"{"unclosed": true"#);
    assert!(matches!(
        bad_hdr,
        Err(Midi2SpecError::HeaderValidationFailed { .. })
    ));

    let snap_a = strict_engine.snapshot();
    let snap_b = strict_engine.snapshot();
    assert_eq!(snap_a, snap_b);
    assert_eq!(snap_a.completed_pe_count, 1);
    assert_eq!(snap_a.timeout_count, 1);
    assert_eq!(snap_a.out_of_order_count, 1);
}
