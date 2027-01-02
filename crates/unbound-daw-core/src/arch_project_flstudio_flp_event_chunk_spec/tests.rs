use super::{
    FlpError, FlpEvent, FlpEventKind, FlpEventPayload, FlpFormat, FlpHeader, FlpPpqSpec,
    encode_flp_header, encode_flp_project, encode_vlq, extract_ppq_spec, parse_flp_events,
    parse_flp_header, parse_flp_project, parse_vlq, summarize_events,
};

#[test]
fn header_round_trip_and_validation() {
    let header = FlpHeader {
        format: FlpFormat::Song,
        channel_count: 16,
        ppq: 96,
        data_length: 128,
    };
    let encoded = encode_flp_header(&header);
    assert!(encoded.is_ok());
    let bytes = encoded.as_ref().ok();
    assert!(bytes.is_some());
    if let Some(raw) = bytes {
        let parsed = parse_flp_header(raw);
        assert_eq!(parsed, Ok(header));
    }
}

#[test]
fn header_rejects_bad_magic_and_truncation() {
    assert_eq!(
        parse_flp_header(&[0u8; 10]),
        Err(FlpError::TruncatedHeader {
            actual: 10,
            expected: 22,
        })
    );

    let mut bad_flhd = [0u8; 22];
    bad_flhd[0..4].copy_from_slice(b"XXXX");
    assert_eq!(
        parse_flp_header(&bad_flhd),
        Err(FlpError::InvalidFlhdMagic { actual: *b"XXXX" })
    );

    let mut bad_flhd_len = [0u8; 22];
    bad_flhd_len[0..4].copy_from_slice(b"FLhd");
    bad_flhd_len[4..8].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(
        parse_flp_header(&bad_flhd_len),
        Err(FlpError::InvalidFlhdLength {
            actual: 8,
            expected: 6,
        })
    );

    let mut bad_fldt = [0u8; 22];
    bad_fldt[0..4].copy_from_slice(b"FLhd");
    bad_fldt[4..8].copy_from_slice(&6u32.to_le_bytes());
    bad_fldt[12..14].copy_from_slice(&96u16.to_le_bytes());
    bad_fldt[14..18].copy_from_slice(b"FLdx");
    assert_eq!(
        parse_flp_header(&bad_fldt),
        Err(FlpError::InvalidFldtMagic { actual: *b"FLdx" })
    );
}

#[test]
fn header_rejects_unsupported_format_and_smpte_ppq() {
    let mut raw = [0u8; 22];
    raw[0..4].copy_from_slice(b"FLhd");
    raw[4..8].copy_from_slice(&6u32.to_le_bytes());
    raw[8..10].copy_from_slice(&7u16.to_le_bytes());
    raw[12..14].copy_from_slice(&96u16.to_le_bytes());
    raw[14..18].copy_from_slice(b"FLdt");
    assert_eq!(
        parse_flp_header(&raw),
        Err(FlpError::UnsupportedFormat { raw: 7 })
    );

    raw[8..10].copy_from_slice(&0u16.to_le_bytes());
    raw[12..14].copy_from_slice(&0xE818u16.to_le_bytes());
    assert_eq!(
        parse_flp_header(&raw),
        Err(FlpError::SmpteDivisionUnsupported { raw: 0xE818 })
    );

    raw[12..14].copy_from_slice(&12u16.to_le_bytes());
    assert_eq!(
        parse_flp_header(&raw),
        Err(FlpError::InvalidPpq {
            ppq: 12,
            min: 24,
            max: 960,
        })
    );
}

#[test]
fn vlq_codec_round_trip_and_errors() {
    let values = [0u32, 1, 127, 128, 16_383, 16_384, 2_097_151, u32::MAX];
    for val in values {
        let mut buf = Vec::new();
        encode_vlq(val, &mut buf);
        let decoded = parse_vlq(&buf, 0);
        assert_eq!(decoded, Ok((val, buf.len())));
    }

    assert_eq!(
        parse_vlq(&[0x80, 0x80], 0),
        Err(FlpError::TruncatedVlq { offset: 0 })
    );
    assert_eq!(
        parse_vlq(&[0x80, 0x80, 0x80, 0x80, 0x10], 0),
        Err(FlpError::VlqOverflow { offset: 0 })
    );
}

#[test]
fn event_kind_classification_and_round_trip() {
    assert_eq!(FlpEventKind::from_event_id(0), FlpEventKind::Byte);
    assert_eq!(FlpEventKind::from_event_id(63), FlpEventKind::Byte);
    assert_eq!(FlpEventKind::from_event_id(64), FlpEventKind::Word);
    assert_eq!(FlpEventKind::from_event_id(127), FlpEventKind::Word);
    assert_eq!(FlpEventKind::from_event_id(128), FlpEventKind::DWord);
    assert_eq!(FlpEventKind::from_event_id(191), FlpEventKind::DWord);
    assert_eq!(FlpEventKind::from_event_id(192), FlpEventKind::Text);
    assert_eq!(FlpEventKind::from_event_id(255), FlpEventKind::Text);

    let events = vec![
        FlpEvent {
            id: 0,
            payload: FlpEventPayload::Byte(1),
        },
        FlpEvent {
            id: 66,
            payload: FlpEventPayload::Word(128),
        },
        FlpEvent {
            id: 156,
            payload: FlpEventPayload::DWord(128_000),
        },
        FlpEvent {
            id: 194,
            payload: FlpEventPayload::Data(b"Demo\0".to_vec()),
        },
        FlpEvent {
            id: 192,
            payload: FlpEventPayload::Data(vec![0x4B, 0x00, 0x69, 0x00, 0x63, 0x00, 0x6B, 0x00]),
        },
    ];

    let encoded = encode_flp_project(FlpFormat::Song, 4, 96, &events);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let project = parse_flp_project(&bytes);
        assert!(project.is_ok());
        if let Ok(proj) = project {
            assert_eq!(proj.header.channel_count, 4);
            assert_eq!(proj.header.ppq, 96);
            assert_eq!(proj.events, events);
            assert_eq!(proj.events[3].decode_utf8(), Ok("Demo"));
            assert_eq!(proj.events[4].decode_utf16le(), Ok(String::from("Kick")));
            let stats = summarize_events(&proj.events);
            assert_eq!(stats.total_events, 5);
            assert_eq!(stats.byte_count, 1);
            assert_eq!(stats.word_count, 1);
            assert_eq!(stats.dword_count, 1);
            assert_eq!(stats.text_count, 2);
            assert_eq!(stats.distinct_ids.len(), 5);
            assert_eq!(stats.id_histogram.get(&194), Some(&1));
        }
    }
}

#[test]
fn event_errors_and_length_mismatch() {
    let mismatch = FlpEvent::new(0, FlpEventPayload::Word(1));
    assert_eq!(
        mismatch,
        Err(FlpError::EventKindMismatch {
            id: 0,
            expected: FlpEventKind::Byte,
            actual: FlpEventKind::Word,
        })
    );

    assert_eq!(
        parse_flp_events(&[66, 0x01]),
        Err(FlpError::TruncatedEventPayload {
            id: 66,
            offset: 0,
            expected: 2,
            available: 1,
        })
    );

    assert_eq!(
        parse_flp_events(&[194, 5, b'a', b'b']),
        Err(FlpError::TruncatedEventPayload {
            id: 194,
            offset: 0,
            expected: 5,
            available: 2,
        })
    );

    let bad_utf8 = FlpEvent {
        id: 194,
        payload: FlpEventPayload::Data(vec![0xFF, 0xFE]),
    };
    assert_eq!(
        bad_utf8.decode_utf8(),
        Err(FlpError::InvalidUtf8Text { id: 194 })
    );

    let bad_utf16 = FlpEvent {
        id: 192,
        payload: FlpEventPayload::Data(vec![0x41]),
    };
    assert_eq!(
        bad_utf16.decode_utf16le(),
        Err(FlpError::InvalidUtf16Text { id: 192 })
    );

    let header = FlpHeader {
        format: FlpFormat::Score,
        channel_count: 1,
        ppq: 192,
        data_length: 10,
    };
    if let Ok(mut raw) = encode_flp_header(&header).map(|h| h.to_vec()) {
        raw.extend_from_slice(&[0u8; 4]);
        assert_eq!(
            parse_flp_project(&raw),
            Err(FlpError::DataChunkLengthMismatch {
                declared: 10,
                actual: 4,
            })
        );
    }
}

#[test]
fn ppq_spec_conversions_and_rescaling() {
    let header = FlpHeader {
        format: FlpFormat::Song,
        channel_count: 2,
        ppq: 140,
        data_length: 0,
    };
    let spec = extract_ppq_spec(&header);
    assert!(spec.is_ok());
    if let Ok(s) = spec {
        assert!(!s.is_standard);
        assert_eq!(s.nearest_standard(), 120);
    }

    let p96 = FlpPpqSpec::default_spec();
    assert!(p96.is_standard);
    assert_eq!(p96.beats_to_ticks(2.5), Ok(240));
    assert_eq!(p96.ticks_to_beats(192), 2.0);
    let secs = p96.ticks_to_seconds(192, 120.0);
    assert_eq!(secs, Ok(1.0));
    assert_eq!(p96.ticks_to_seconds(192, 0.0), Err(FlpError::InvalidTempo));

    if let Ok(p384) = FlpPpqSpec::parse(384) {
        assert_eq!(p96.rescale_ticks(96, p384), Ok(384));
        assert_eq!(p384.rescale_ticks(192, p96), Ok(48));
    }
}

#[test]
fn error_display_messages_are_chinese() {
    let err = FlpError::InvalidPpq {
        ppq: 10,
        min: 24,
        max: 960,
    };
    let text = err.to_string();
    assert!(text.contains("PPQ"));
    assert!(text.contains("超出有效范围"));
}
