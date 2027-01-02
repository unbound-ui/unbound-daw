use super::*;

#[test]
fn muid_roundtrip_and_boundaries() {
    assert!(Muid28::new(0x1000_0000).is_err());
    let broadcast = Muid28::broadcast();
    assert!(broadcast.is_broadcast());
    assert!(!broadcast.is_unicast());
    assert_eq!(broadcast.to_sysex_bytes(), [0x7F, 0x7F, 0x7F, 0x7F]);

    let sample = Muid28::new(0x0A5C_3F12).ok();
    assert!(sample.is_some());
    if let Some(m) = sample {
        assert!(m.is_unicast());
        let encoded = m.to_sysex_bytes();
        assert_eq!(Muid28::from_sysex_bytes(encoded).ok(), Some(m));
    }

    assert!(Muid28::from_sysex_bytes([0x80, 0x00, 0x00, 0x00]).is_err());
}

#[test]
fn u14_lsb_roundtrip_and_rejection() {
    let encoded = encode_u14_lsb(0x2A55, "header_length").ok();
    assert!(encoded.is_some());
    if let Some(bytes) = encoded {
        assert_eq!(decode_u14_lsb(bytes, "header_length").ok(), Some(0x2A55));
    }
    assert!(encode_u14_lsb(0x4000, "header_length").is_err());
    assert!(decode_u14_lsb([0x01, 0x80], "data_length").is_err());
}

#[test]
fn capability_inquiry_validation() {
    let src = Muid28::new(0x0000_1234).ok();
    let dst = Muid28::broadcast();
    assert!(src.is_some());
    if let Some(source_muid) = src {
        let valid = CapabilityInquiry {
            device_id: 0x7F,
            ci_version: 0x02,
            source_muid,
            destination_muid: dst,
            category_support: 0x0E,
            receivable_max_sysex_size: 512,
            num_simultaneous_requests: 4,
            pe_major_version: 1,
            pe_minor_version: 0,
        };
        assert!(valid.validate().is_ok());
        assert!(valid.supports_property_exchange());

        let too_small = CapabilityInquiry {
            receivable_max_sysex_size: 64,
            ..valid
        };
        assert_eq!(
            too_small.validate().err(),
            Some(MidiCiPeError::MaxSysExSizeTooSmall { size: 64 })
        );

        let bad_device = CapabilityInquiry {
            device_id: 0x80,
            ..valid
        };
        assert_eq!(
            bad_device.validate().err(),
            Some(MidiCiPeError::InvalidDeviceId { device_id: 0x80 })
        );
    }
}

#[test]
fn property_exchange_header_validation() {
    let get_hdr = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::Get,
        r#"{"resource":"ResourceList","offset":0,"limit":16}"#,
    );
    assert!(get_hdr.is_ok());
    if let Ok(h) = get_hdr {
        assert_eq!(h.resource(), Some("ResourceList"));
        assert_eq!(h.mutual_encoding(), "ASCII");
    }

    let missing_res =
        PropertyExchangeHeader::parse_and_validate(PropertyExchangeKind::Get, r#"{"offset":0}"#);
    assert_eq!(
        missing_res.err(),
        Some(MidiCiPeError::MissingHeaderField { field: "resource" })
    );

    let reply_ok = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::GetReply,
        r#"{"status":200,"mutualEncoding":"Mcoded7"}"#,
    );
    assert!(reply_ok.is_ok());
    if let Ok(h) = reply_ok {
        assert_eq!(h.status(), Some(200));
        assert_eq!(h.mutual_encoding(), "Mcoded7");
    }

    let bad_status = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::SetReply,
        r#"{"status":999}"#,
    );
    assert_eq!(
        bad_status.err(),
        Some(MidiCiPeError::InvalidHeaderStatus { status: 999 })
    );

    let dup_key = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::Get,
        r#"{"resource":"A","resource":"B"}"#,
    );
    assert_eq!(
        dup_key.err(),
        Some(MidiCiPeError::DuplicateJsonKey {
            key: "resource".to_string()
        })
    );

    let non_ascii = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::Get,
        "{\"resource\":\"参数\"}",
    );
    assert!(matches!(
        non_ascii.err(),
        Some(MidiCiPeError::HeaderNotAscii { .. })
    ));

    let bad_enc = PropertyExchangeHeader::parse_and_validate(
        PropertyExchangeKind::Set,
        r#"{"resource":"Patch","mutualEncoding":"Raw8"}"#,
    );
    assert_eq!(
        bad_enc.err(),
        Some(MidiCiPeError::UnsupportedMutualEncoding {
            encoding: "Raw8".to_string()
        })
    );
}

#[test]
fn chunk_length_and_seven_bit_validation() {
    let src = Muid28::new(1).ok();
    let dst = Muid28::new(2).ok();
    if let (Some(source_muid), Some(destination_muid)) = (src, dst) {
        let header = r#"{"resource":"DeviceInfo"}"#.to_string();
        let bad_len = PropertyExchangeChunk {
            kind: PropertyExchangeKind::Get,
            source_muid,
            destination_muid,
            request_id: 7,
            header_length: header.len() as u16 + 1,
            header_json: header.clone(),
            num_chunks: 1,
            chunk_number: 1,
            data_length: 0,
            body_bytes: Vec::new(),
        };
        assert!(matches!(
            bad_len.validate().err(),
            Some(MidiCiPeError::HeaderLengthMismatch { .. })
        ));

        let bad_body = PropertyExchangeChunk {
            header_length: header.len() as u16,
            data_length: 1,
            body_bytes: vec![0x81],
            ..bad_len
        };
        assert_eq!(
            bad_body.validate().err(),
            Some(MidiCiPeError::BodyNotSevenBit {
                offset: 0,
                byte: 0x81
            })
        );
    }
}

#[test]
fn multi_chunk_assembly_and_guards() {
    let src = Muid28::new(10).ok();
    let dst = Muid28::new(20).ok();
    if let (Some(source_muid), Some(destination_muid)) = (src, dst) {
        let mut assembler = PropertyExchangeAssembler::new(2, 64);
        let hdr = r#"{"status":200,"mutualEncoding":"ASCII"}"#.to_string();
        let part1 = br#"{"name":"Unbound"#.to_vec();
        let part2 = br#" DAW"}"#.to_vec();

        let c1 = PropertyExchangeChunk {
            kind: PropertyExchangeKind::GetReply,
            source_muid,
            destination_muid,
            request_id: 1,
            header_length: hdr.len() as u16,
            header_json: hdr,
            num_chunks: 2,
            chunk_number: 1,
            data_length: part1.len() as u16,
            body_bytes: part1,
        };
        assert_eq!(assembler.ingest(&c1, 100).ok(), Some(None));
        assert_eq!(assembler.active_count(), 1);
        assert_eq!(
            assembler.ingest(&c1, 101).err(),
            Some(MidiCiPeError::DuplicateChunk { chunk_number: 1 })
        );

        let c2 = PropertyExchangeChunk {
            kind: PropertyExchangeKind::GetReply,
            source_muid,
            destination_muid,
            request_id: 1,
            header_length: 0,
            header_json: String::new(),
            num_chunks: 2,
            chunk_number: 2,
            data_length: part2.len() as u16,
            body_bytes: part2,
        };
        let done = assembler.ingest(&c2, 105).ok().flatten();
        assert!(done.is_some());
        if let Some(msg) = done {
            assert_eq!(msg.body_bytes, br#"{"name":"Unbound DAW"}"#);
        }
        assert_eq!(assembler.active_count(), 0);
    }
}

#[test]
fn assembler_enforces_simultaneous_limit_and_eviction() {
    let src = Muid28::new(100).ok();
    let dst = Muid28::new(200).ok();
    if let (Some(source_muid), Some(destination_muid)) = (src, dst) {
        let mut assembler = PropertyExchangeAssembler::new(1, 32);
        let hdr = r#"{"resource":"ProgramList"}"#.to_string();
        let make_first = |req_id: u8| PropertyExchangeChunk {
            kind: PropertyExchangeKind::Get,
            source_muid,
            destination_muid,
            request_id: req_id,
            header_length: hdr.len() as u16,
            header_json: hdr.clone(),
            num_chunks: 2,
            chunk_number: 1,
            data_length: 0,
            body_bytes: Vec::new(),
        };
        assert!(assembler.ingest(&make_first(1), 10).is_ok());
        assert_eq!(
            assembler.ingest(&make_first(2), 11).err(),
            Some(MidiCiPeError::TooManySimultaneousRequests {
                active: 1,
                limit: 1
            })
        );
        assert_eq!(assembler.evict_stale(50, 20), 1);
        assert_eq!(assembler.active_count(), 0);
    }
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let msg = MidiCiPeError::MuidOutOfRange { value: 0x1000_0000 }.to_string();
    assert!(msg.contains("MUID"));
    assert!(msg.contains("超出"));
    let sub = PropertyExchangeKind::from_sub_id_2(0x32);
    assert_eq!(sub, Some(PropertyExchangeKind::Get));
    assert_eq!(PropertyExchangeKind::Get.sub_id_2(), 0x32);
}
