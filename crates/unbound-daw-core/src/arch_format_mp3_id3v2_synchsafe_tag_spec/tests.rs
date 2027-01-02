use super::{
    Id3v2Header, Id3v2HeaderFlags, Id3v2SpecError, Id3v2Version, TextEncoding,
    collect_text_frame_summary, decode_frame_size, decode_synchsafe, encode_frame_size,
    encode_synchsafe, max_synchsafe_value, parse_extended_header, validate_frame_id,
    validate_text_frame_payload,
};

#[test]
fn synchsafe_roundtrip_and_boundaries() {
    let max = max_synchsafe_value();
    let samples = [0_u32, 1, 0x7F, 0x80, 0x3FFF, 0x4000, 0x001F_FFFF, max];
    for value in samples {
        let encoded = encode_synchsafe(value);
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert!(bytes.iter().all(|b| (b & 0x80) == 0));
            let decoded = decode_synchsafe(bytes);
            assert_eq!(decoded, Ok(value));
        }
    }
    assert_eq!(
        encode_synchsafe(max + 1),
        Err(Id3v2SpecError::SynchsafeOverflow { value: max + 1 })
    );
    assert_eq!(
        decode_synchsafe([0x00, 0x80, 0x00, 0x00]),
        Err(Id3v2SpecError::InvalidSynchsafeByte {
            index: 1,
            value: 0x80
        })
    );
}

#[test]
fn frame_size_differs_between_v23_and_v24() {
    let size = 300_u32;
    let v23 = encode_frame_size(Id3v2Version::V23, size);
    assert_eq!(v23, Ok([0x00, 0x00, 0x01, 0x2C]));
    assert_eq!(
        decode_frame_size(Id3v2Version::V23, [0x00, 0x00, 0x01, 0x2C]),
        Ok(size)
    );

    let v24 = encode_frame_size(Id3v2Version::V24, size);
    assert_eq!(v24, Ok([0x00, 0x00, 0x02, 0x2C]));
    assert_eq!(
        decode_frame_size(Id3v2Version::V24, [0x00, 0x00, 0x02, 0x2C]),
        Ok(size)
    );
    assert!(decode_frame_size(Id3v2Version::V24, [0x00, 0x00, 0x01, 0xAC]).is_err());
}

#[test]
fn header_parse_encode_and_flag_rules() {
    let header = Id3v2Header {
        version: Id3v2Version::V24,
        revision: 0,
        flags: Id3v2HeaderFlags {
            unsynchronisation: true,
            extended_header: true,
            experimental: false,
            footer_present: true,
        },
        tag_size: 2048,
    };
    let encoded = header.encode();
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let parsed = Id3v2Header::parse(&bytes);
        assert_eq!(parsed, Ok(header));
        assert_eq!(header.total_bytes_with_affixes(), 2068);
    }

    assert_eq!(
        Id3v2HeaderFlags::parse(Id3v2Version::V23, 0x10),
        Err(Id3v2SpecError::FooterNotSupportedInV23)
    );
    assert_eq!(
        Id3v2HeaderFlags::parse(Id3v2Version::V24, 0x08),
        Err(Id3v2SpecError::ReservedHeaderFlagBits { bits: 0x08 })
    );
    assert_eq!(
        Id3v2Header::parse(b"IDX\x04\x00\x00\x00\x00\x00\x00"),
        Err(Id3v2SpecError::InvalidHeaderMagic)
    );
}

#[test]
fn extended_header_v23_and_v24_validation() {
    let v23_with_crc = [0, 0, 0, 10, 0x80, 0x00, 0, 0, 0, 32];
    let parsed_v23 = parse_extended_header(Id3v2Version::V23, 64, &v23_with_crc);
    assert!(parsed_v23.is_ok());
    if let Ok(ext) = parsed_v23 {
        assert_eq!(ext.total_size, 14);
        assert!(ext.has_crc);
        assert_eq!(ext.padding_size, Some(32));
    }

    let v23_bad_flag = [0, 0, 0, 6, 0x40, 0x00, 0, 0, 0, 0];
    assert_eq!(
        parse_extended_header(Id3v2Version::V23, 64, &v23_bad_flag),
        Err(Id3v2SpecError::ReservedExtendedFlagBits {
            version: Id3v2Version::V23,
            bits: 0x4000
        })
    );

    let v24_valid = [0, 0, 0, 6, 1, 0x70];
    let parsed_v24 = parse_extended_header(Id3v2Version::V24, 64, &v24_valid);
    assert!(parsed_v24.is_ok());
    if let Ok(ext) = parsed_v24 {
        assert_eq!(ext.total_size, 6);
        assert!(ext.is_update);
        assert!(ext.has_crc);
        assert!(ext.has_restrictions);
        assert_eq!(ext.padding_size, None);
    }

    let v24_bad_len = [0, 0, 0, 5, 1, 0x00];
    assert_eq!(
        parse_extended_header(Id3v2Version::V24, 64, &v24_bad_len),
        Err(Id3v2SpecError::InvalidExtendedHeaderSize {
            version: Id3v2Version::V24,
            size: 5
        })
    );
}

#[test]
fn text_frame_encoding_boundaries() {
    assert_eq!(
        validate_text_frame_payload(Id3v2Version::V23, &[0x03, b'o', b'k']),
        Err(Id3v2SpecError::UnsupportedTextEncoding {
            version: Id3v2Version::V23,
            encoding: 0x03
        })
    );

    let utf8_ok = validate_text_frame_payload(Id3v2Version::V24, &[0x03, b'a', 0x00, b'b', 0x00]);
    assert!(utf8_ok.is_ok());
    if let Ok(frame) = utf8_ok {
        assert_eq!(frame.encoding, TextEncoding::Utf8);
        assert_eq!(frame.segment_count, 2);
    }

    assert_eq!(
        validate_text_frame_payload(Id3v2Version::V24, &[0x03, 0xFF, 0xFE]),
        Err(Id3v2SpecError::InvalidUtf8Payload)
    );
    assert_eq!(
        validate_text_frame_payload(Id3v2Version::V23, &[0x01, b'a', b'b']),
        Err(Id3v2SpecError::MissingUtf16Bom)
    );
    assert_eq!(
        validate_text_frame_payload(Id3v2Version::V24, &[0x02, 0x00, 0x41, 0x00]),
        Err(Id3v2SpecError::OddUtf16ByteLength { len: 3 })
    );
    let utf16_ok = validate_text_frame_payload(
        Id3v2Version::V23,
        &[0x01, 0xFF, 0xFE, b'A', 0x00, 0x00, 0x00, b'B', 0x00],
    );
    assert!(utf16_ok.is_ok());
    if let Ok(frame) = utf16_ok {
        assert_eq!(frame.encoding, TextEncoding::Utf16WithBom);
        assert_eq!(frame.segment_count, 2);
    }
}

#[test]
fn frame_id_and_text_summary_collection() {
    assert!(validate_frame_id(*b"TIT2").is_ok());
    assert!(validate_frame_id(*b"tit2").is_err());

    let mut body = Vec::new();
    body.extend_from_slice(b"TIT2");
    body.extend_from_slice(&[0, 0, 0, 5]);
    body.extend_from_slice(&[0, 0]);
    body.extend_from_slice(&[0x03, b'T', b'e', b's', b't']);

    body.extend_from_slice(b"COMM");
    body.extend_from_slice(&[0, 0, 0, 1]);
    body.extend_from_slice(&[0, 0]);
    body.push(0x00);

    body.extend_from_slice(b"TPE1");
    body.extend_from_slice(&[0, 0, 0, 3]);
    body.extend_from_slice(&[0, 0]);
    body.extend_from_slice(&[0x00, b'O', b'K']);

    body.extend_from_slice(&[0, 0, 0, 0]);

    let summary = collect_text_frame_summary(Id3v2Version::V24, &body, 8);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.frame_count, 2);
        assert!(s.unique_ids.contains("TIT2"));
        assert!(s.unique_ids.contains("TPE1"));
        assert_eq!(s.encoding_counts.get(&TextEncoding::Utf8), Some(&1));
        assert_eq!(s.encoding_counts.get(&TextEncoding::Iso88591), Some(&1));
        assert_eq!(s.padding_bytes, 4);
    }

    assert_eq!(
        collect_text_frame_summary(Id3v2Version::V24, &body, 1),
        Err(Id3v2SpecError::TooManyTextFrames { count: 2, max: 1 })
    );
}

#[test]
fn error_messages_contain_simplified_chinese() {
    let errors = [
        Id3v2SpecError::InvalidHeaderMagic,
        Id3v2SpecError::FooterNotSupportedInV23,
        Id3v2SpecError::EmptyTextFramePayload,
        Id3v2SpecError::MissingUtf16Bom,
        Id3v2SpecError::InvalidUtf8Payload,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
