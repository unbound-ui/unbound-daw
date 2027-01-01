use super::*;

fn build_v24_tag(frames: &[(&str, &[u8], [u8; 2])], padding: usize, with_footer: bool) -> Vec<u8> {
    let mut body = Vec::new();
    for (id, payload, flags) in frames {
        body.extend_from_slice(id.as_bytes());
        let encoded_len = match encode_synchsafe_u32(payload.len() as u32) {
            Ok(bytes) => bytes,
            Err(_) => [0, 0, 0, 0],
        };
        body.extend_from_slice(&encoded_len);
        body.extend_from_slice(flags);
        body.extend_from_slice(payload);
    }
    body.resize(body.len() + padding, 0);

    let flags = Id3v2TagFlags {
        unsynchronisation: false,
        extended_header: false,
        experimental: false,
        footer_present: with_footer,
        unknown_bits: 0,
    };
    let header = Id3v2TagHeader {
        version: Id3v2Version::V2_4,
        revision: 0,
        flags,
        tag_size: body.len() as u32,
    };
    let mut tag = Vec::new();
    if let Ok(hdr_bytes) = encode_tag_header(&header) {
        tag.extend_from_slice(&hdr_bytes);
    }
    tag.extend_from_slice(&body);
    if with_footer && let Ok(hdr_bytes) = encode_tag_header(&header) {
        let mut ftr = hdr_bytes;
        ftr[0] = b'3';
        ftr[1] = b'D';
        ftr[2] = b'I';
        tag.extend_from_slice(&ftr);
    }
    tag
}

#[test]
fn synchsafe_roundtrip_and_msb_rejection() -> Result<(), Id3v2SpecError> {
    for &sample in &[0u32, 127, 128, 257, 0x0001_2345, 0x0FFF_FFFF] {
        let encoded = encode_synchsafe_u32(sample)?;
        assert!(is_valid_synchsafe(encoded));
        let decoded = decode_synchsafe_u32(encoded)?;
        assert_eq!(decoded, sample);
    }
    assert!(matches!(
        encode_synchsafe_u32(0x1000_0000),
        Err(Id3v2SpecError::SynchsafeOverflow { .. })
    ));
    let invalid = [0x00, 0x80, 0x00, 0x01];
    assert!(!is_valid_synchsafe(invalid));
    assert!(matches!(
        decode_synchsafe_u32(invalid),
        Err(Id3v2SpecError::InvalidSynchsafeByte {
            index: 1,
            byte: 0x80
        })
    ));
    Ok(())
}

#[test]
fn tag_header_encode_decode_and_version_footer_guard() -> Result<(), Id3v2SpecError> {
    let header = Id3v2TagHeader {
        version: Id3v2Version::V2_4,
        revision: 0,
        flags: Id3v2TagFlags {
            unsynchronisation: true,
            extended_header: false,
            experimental: true,
            footer_present: true,
            unknown_bits: 0,
        },
        tag_size: 1024,
    };
    let raw = encode_tag_header(&header)?;
    let parsed = parse_tag_header(&raw)?;
    assert_eq!(parsed, header);
    assert_eq!(parsed.total_tag_bytes(), 10 + 1024 + 10);

    let bad_v23 = Id3v2TagHeader {
        version: Id3v2Version::V2_3,
        ..header
    };
    assert!(matches!(
        encode_tag_header(&bad_v23),
        Err(Id3v2SpecError::UnexpectedFlagForVersion {
            version_major: 3,
            ..
        })
    ));
    Ok(())
}

#[test]
fn unsynchronisation_encode_decode_and_error() -> Result<(), Id3v2SpecError> {
    let original = vec![0x01, 0xFF, 0xE0, 0xFF, 0x00, 0xFF, 0x12, 0x42];
    let encoded = apply_unsynchronisation(&original);
    assert_eq!(
        encoded,
        vec![0x01, 0xFF, 0x00, 0xE0, 0xFF, 0x00, 0x00, 0xFF, 0x12, 0x42]
    );
    let decoded = remove_unsynchronisation(&encoded)?;
    assert_eq!(decoded, original);

    let illegal = vec![0xFF, 0xFB];
    assert!(matches!(
        remove_unsynchronisation(&illegal),
        Err(Id3v2SpecError::InvalidUnsynchronisation { offset: 0 })
    ));
    Ok(())
}

#[test]
fn frame_headers_v22_v23_v24_parse_accurately() -> Result<(), Id3v2SpecError> {
    let v22 = [b'T', b'T', b'2', 0x00, 0x00, 0x05];
    let h22 = parse_frame_header(Id3v2Version::V2_2, &v22)?;
    assert_eq!(h22.frame_id, "TT2");
    assert_eq!(h22.payload_size, 5);
    assert_eq!(h22.header_size, 6);
    assert_eq!(h22.category, Id3v2FrameCategory::TextInfo);

    let v23 = [b'T', b'I', b'T', b'2', 0x00, 0x00, 0x01, 0x00, 0x80, 0x40];
    let h23 = parse_frame_header(Id3v2Version::V2_3, &v23)?;
    assert_eq!(h23.frame_id, "TIT2");
    assert_eq!(h23.payload_size, 256);
    assert!(h23.flags.tag_alter_preservation);
    assert!(h23.flags.encryption);

    let v24 = [b'C', b'H', b'A', b'P', 0x00, 0x00, 0x01, 0x00, 0x40, 0x03];
    let h24 = parse_frame_header(Id3v2Version::V2_4, &v24)?;
    assert_eq!(h24.frame_id, "CHAP");
    assert_eq!(h24.payload_size, 128);
    assert!(h24.flags.tag_alter_preservation);
    assert!(h24.flags.unsynchronisation);
    assert!(h24.flags.data_length_indicator);
    assert_eq!(h24.category, Id3v2FrameCategory::Chapter);
    Ok(())
}

#[test]
fn parse_full_v24_tag_with_padding_and_footer() -> Result<(), Id3v2SpecError> {
    let tag_bytes = build_v24_tag(
        &[
            ("TIT2", b"\x03Hello", [0x00, 0x00]),
            ("TPE1", b"\x03Artist", [0x00, 0x00]),
            ("COMM", b"\x03eng\x00Note", [0x00, 0x00]),
        ],
        12,
        true,
    );
    let parsed_a = parse_id3v2_tag(&tag_bytes)?;
    let parsed_b = parse_id3v2_tag(&tag_bytes)?;
    assert_eq!(parsed_a.frames.len(), 3);
    assert_eq!(parsed_a.padding_bytes, 12);
    assert!(parsed_a.footer.is_some());
    assert_eq!(parsed_a.digest_fnv1a64, parsed_b.digest_fnv1a64);
    assert_eq!(parsed_a.seen_frame_ids.len(), 3);
    assert!(parsed_a.seen_frame_ids.contains("TIT2"));
    assert_eq!(
        parsed_a
            .category_counts
            .get(Id3v2FrameCategory::TextInfo.label_zh()),
        Some(&2)
    );
    assert_eq!(
        parsed_a
            .category_counts
            .get(Id3v2FrameCategory::Comment.label_zh()),
        Some(&1)
    );
    Ok(())
}

#[test]
fn extended_header_v24_and_v23_parsing() -> Result<(), Id3v2SpecError> {
    let v24_ext = [
        0x00, 0x00, 0x00, 15, 0x01, 0x70, 0x00, 0x05, 0x01, 0x02, 0x03, 0x04, 0x05, 0x01, 0xAA,
    ];
    let ext24 = parse_extended_header(Id3v2Version::V2_4, &v24_ext)?;
    assert_eq!(ext24.header_size, 15);
    assert!(ext24.is_update);
    assert!(ext24.crc32.is_some());
    assert_eq!(ext24.restrictions_byte, Some(0xAA));

    let v23_ext = [
        0x00, 0x00, 0x00, 0x0A, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0xDE, 0xAD, 0xBE, 0xEF,
    ];
    let ext23 = parse_extended_header(Id3v2Version::V2_3, &v23_ext)?;
    assert_eq!(ext23.header_size, 14);
    assert_eq!(ext23.crc32, Some(0xDEAD_BEEF));
    Ok(())
}

#[test]
fn chinese_labels_and_error_messages_are_non_empty() -> Result<(), Id3v2SpecError> {
    for v in [Id3v2Version::V2_2, Id3v2Version::V2_3, Id3v2Version::V2_4] {
        assert!(!v.label_zh().is_empty());
    }
    for e in [
        Id3v2TextEncoding::Iso8859_1,
        Id3v2TextEncoding::Utf16WithBom,
        Id3v2TextEncoding::Utf16Be,
        Id3v2TextEncoding::Utf8,
    ] {
        assert_eq!(Id3v2TextEncoding::from_byte(e.to_byte())?, e);
        assert!(!e.label_zh().is_empty());
    }
    let err = Id3v2SpecError::InvalidHeaderMagic;
    assert!(err.to_string().contains("魔数"));
    let mismatch = validate_footer_matches_header(
        &Id3v2TagHeader {
            version: Id3v2Version::V2_4,
            revision: 0,
            flags: Id3v2TagFlags::from_byte(FLAG_FOOTER),
            tag_size: 10,
        },
        &Id3v2Footer {
            version: Id3v2Version::V2_4,
            revision: 0,
            flags: Id3v2TagFlags::from_byte(FLAG_FOOTER),
            tag_size: 20,
        },
    );
    assert!(matches!(
        mismatch,
        Err(Id3v2SpecError::FooterMismatch { .. })
    ));
    Ok(())
}
