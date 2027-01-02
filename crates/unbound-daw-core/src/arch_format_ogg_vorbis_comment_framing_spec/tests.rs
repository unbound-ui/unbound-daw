use super::*;

fn build_ident_packet(
    version: u32,
    channels: u8,
    sample_rate: u32,
    max_bps: i32,
    nominal_bps: i32,
    min_bps: i32,
    blocksize_0_exp: u8,
    blocksize_1_exp: u8,
    framing: u8,
) -> Vec<u8> {
    let mut packet = Vec::with_capacity(30);
    packet.push(0x01);
    packet.extend_from_slice(b"vorbis");
    packet.extend_from_slice(&version.to_le_bytes());
    packet.push(channels);
    packet.extend_from_slice(&sample_rate.to_le_bytes());
    packet.extend_from_slice(&max_bps.to_le_bytes());
    packet.extend_from_slice(&nominal_bps.to_le_bytes());
    packet.extend_from_slice(&min_bps.to_le_bytes());
    packet.push((blocksize_1_exp << 4) | (blocksize_0_exp & 0x0F));
    packet.push(framing);
    packet
}

fn build_setup_packet(extra_bytes: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(7 + extra_bytes.len());
    packet.push(0x05);
    packet.extend_from_slice(b"vorbis");
    packet.extend_from_slice(extra_bytes);
    packet
}

#[test]
fn parses_valid_header_triplet_and_normalizes_tags() {
    let policy = VorbisTagPolicy::default_strict();
    let ident = build_ident_packet(0, 2, 48_000, 320_000, 192_000, 128_000, 8, 11, 0x01);
    let comment = encode_comment_header(
        "Unbound-DAW",
        &[
            ("title", "晨曦交响"),
            ("Artist", "林音"),
            ("artist", "合唱团"),
            ("TRACKNUMBER", "1"),
        ],
        &policy,
    );
    let Ok(comment_bytes) = comment else {
        assert!(false, "预期合法注释头编码成功");
        return;
    };
    let setup = build_setup_packet(&[0x12, 0x34, 0x01]);

    let result = validate_header_triplet(&[&ident, &comment_bytes, &setup], &policy);
    let Ok(triplet) = result else {
        assert!(false, "预期三包头校验通过");
        return;
    };

    assert_eq!(triplet.ident.version, 0);
    assert_eq!(triplet.ident.audio_channels, 2);
    assert_eq!(triplet.ident.audio_sample_rate, 48_000);
    assert_eq!(triplet.ident.blocksize_0, 256);
    assert_eq!(triplet.ident.blocksize_1, 2048);
    assert!(triplet.ident.framing_flag);

    assert_eq!(triplet.comment.vendor, "Unbound-DAW");
    assert_eq!(triplet.comment.raw_entries.len(), 4);
    assert_eq!(
        triplet.comment.tags.get("TITLE"),
        Some(&vec!["晨曦交响".to_string()])
    );
    assert_eq!(
        triplet.comment.tags.get("ARTIST"),
        Some(&vec!["林音".to_string(), "合唱团".to_string()])
    );

    let mut required = BTreeSet::new();
    required.insert("title".to_string());
    required.insert("album".to_string());
    let missing = missing_required_tags(&triplet.comment, &required);
    assert_eq!(missing.len(), 1);
    assert!(missing.contains("ALBUM"));

    assert_eq!(triplet.setup.payload_len, 3);
    assert!(triplet.setup.framing_bit);
}

#[test]
fn rejects_invalid_ident_fields() {
    let short = parse_ident_header(&[0x01, b'v', b'o']);
    assert!(matches!(
        short,
        Err(OggVorbisSpecError::HeaderPacketTooShort {
            packet_kind: VorbisHeaderKind::Identification,
            ..
        })
    ));

    let mut bad_sig = build_ident_packet(0, 2, 44_100, 0, 128_000, 0, 8, 10, 0x01);
    bad_sig[1] = b'x';
    assert_eq!(
        parse_ident_header(&bad_sig),
        Err(OggVorbisSpecError::InvalidVorbisSignature {
            packet_kind: VorbisHeaderKind::Identification,
        })
    );

    let bad_version = build_ident_packet(1, 2, 44_100, 0, 128_000, 0, 8, 10, 0x01);
    assert_eq!(
        parse_ident_header(&bad_version),
        Err(OggVorbisSpecError::UnsupportedVorbisVersion { version: 1 })
    );

    let zero_channels = build_ident_packet(0, 0, 44_100, 0, 128_000, 0, 8, 10, 0x01);
    assert_eq!(
        parse_ident_header(&zero_channels),
        Err(OggVorbisSpecError::InvalidAudioChannels { channels: 0 })
    );

    let zero_rate = build_ident_packet(0, 2, 0, 0, 128_000, 0, 8, 10, 0x01);
    assert_eq!(
        parse_ident_header(&zero_rate),
        Err(OggVorbisSpecError::InvalidSampleRate { sample_rate: 0 })
    );

    let bad_bitrate = build_ident_packet(0, 2, 44_100, 100_000, 150_000, 200_000, 8, 10, 0x01);
    assert_eq!(
        parse_ident_header(&bad_bitrate),
        Err(OggVorbisSpecError::InvalidBitrateBounds {
            min_bps: 200_000,
            nominal_bps: 150_000,
            max_bps: 100_000,
        })
    );

    let bad_blocksize = build_ident_packet(0, 2, 44_100, 0, 128_000, 0, 11, 8, 0x01);
    assert_eq!(
        parse_ident_header(&bad_blocksize),
        Err(OggVorbisSpecError::InvalidBlocksizeCombination {
            blocksize_0_exp: 11,
            blocksize_1_exp: 8,
        })
    );

    let no_framing = build_ident_packet(0, 2, 44_100, 0, 128_000, 0, 8, 10, 0x00);
    assert_eq!(
        parse_ident_header(&no_framing),
        Err(OggVorbisSpecError::MissingFramingFlag {
            packet_kind: VorbisHeaderKind::Identification,
        })
    );
}

#[test]
fn rejects_header_order_and_duplicate_errors() {
    let policy = VorbisTagPolicy::default_strict();
    let ident = build_ident_packet(0, 2, 44_100, 0, 128_000, 0, 8, 10, 0x01);
    let comment = match encode_comment_header("v", &[], &policy) {
        Ok(bytes) => bytes,
        Err(_) => {
            assert!(false, "注释头编码失败");
            return;
        }
    };
    let setup = build_setup_packet(&[0x01]);

    assert_eq!(
        validate_header_triplet(&[&ident, &comment], &policy),
        Err(OggVorbisSpecError::IncompleteHeaderSequence { received_count: 2 })
    );

    assert_eq!(
        validate_header_triplet(&[&ident, &ident, &setup], &policy),
        Err(OggVorbisSpecError::DuplicateHeaderPacket {
            packet_kind: VorbisHeaderKind::Identification,
        })
    );

    assert_eq!(
        validate_header_triplet(&[&comment, &ident, &setup], &policy),
        Err(OggVorbisSpecError::InvalidHeaderOrder {
            expected: VorbisHeaderKind::Identification,
            actual: VorbisHeaderKind::Comment,
        })
    );

    let bad_setup = build_setup_packet(&[0x00]);
    assert_eq!(
        parse_setup_header(&bad_setup),
        Err(OggVorbisSpecError::MissingFramingFlag {
            packet_kind: VorbisHeaderKind::Setup,
        })
    );
}

#[test]
fn validates_comment_utf8_keys_values_and_framing() {
    let mut policy = VorbisTagPolicy::default_strict();
    policy.max_tags = 2;
    policy.max_key_len = 8;
    policy.max_value_len = 12;

    assert!(matches!(
        encode_comment_header("v", &[("TITLE", "A"), ("title", "B")], &policy),
        Err(OggVorbisSpecError::DuplicateUniqueTag { .. })
    ));

    assert!(matches!(
        encode_comment_header("v", &[("A", "1"), ("B", "2"), ("C", "3")], &policy),
        Err(OggVorbisSpecError::TagCountLimitExceeded {
            actual: 3,
            limit: 2
        })
    ));

    assert!(matches!(
        encode_comment_header("v", &[("VERY_LONG_KEY", "1")], &policy),
        Err(OggVorbisSpecError::TagKeyTooLong { .. })
    ));

    assert!(matches!(
        encode_comment_header("v", &[("NOTE", "1234567890123")], &policy),
        Err(OggVorbisSpecError::TagValueTooLong { .. })
    ));

    assert!(matches!(
        encode_comment_header("v", &[("BAD\nKEY", "1")], &policy),
        Err(OggVorbisSpecError::InvalidTagKeyChar { .. })
    ));

    assert!(matches!(
        encode_comment_header("v", &[("NOTE", "line1\nline2")], &policy),
        Err(OggVorbisSpecError::ForbiddenControlCharInValue { .. })
    ));

    let mut raw = Vec::new();
    raw.push(0x03);
    raw.extend_from_slice(b"vorbis");
    raw.extend_from_slice(&1u32.to_le_bytes());
    raw.push(b'v');
    raw.extend_from_slice(&1u32.to_le_bytes());
    raw.extend_from_slice(&4u32.to_le_bytes());
    raw.extend_from_slice(b"NOEQ");
    raw.push(0x01);
    assert_eq!(
        parse_comment_header(&raw, &VorbisTagPolicy::default_strict()),
        Err(OggVorbisSpecError::MissingTagSeparator { index: 0 })
    );

    let mut bad_utf8 = Vec::new();
    bad_utf8.push(0x03);
    bad_utf8.extend_from_slice(b"vorbis");
    bad_utf8.extend_from_slice(&2u32.to_le_bytes());
    bad_utf8.extend_from_slice(&[0xFF, 0xFE]);
    bad_utf8.extend_from_slice(&0u32.to_le_bytes());
    bad_utf8.push(0x01);
    assert_eq!(
        parse_comment_header(&bad_utf8, &VorbisTagPolicy::default_strict()),
        Err(OggVorbisSpecError::InvalidUtf8 {
            field_name: "vendor_string",
        })
    );

    let mut trailing = match encode_comment_header("v", &[], &VorbisTagPolicy::default_strict()) {
        Ok(bytes) => bytes,
        Err(_) => {
            assert!(false, "注释头编码失败");
            return;
        }
    };
    trailing.push(0xAA);
    assert_eq!(
        parse_comment_header(&trailing, &VorbisTagPolicy::default_strict()),
        Err(OggVorbisSpecError::TrailingBytesInCommentHeader { remaining_len: 1 })
    );
}

#[test]
fn validates_granule_monotonicity_and_flags() {
    let pages = vec![
        OggGranulePage {
            stream_serial: 42,
            page_sequence: 0,
            granule_position: 0,
            is_bos: true,
            is_eos: false,
            header_packet: Some(VorbisHeaderKind::Identification),
        },
        OggGranulePage {
            stream_serial: 42,
            page_sequence: 1,
            granule_position: 0,
            is_bos: false,
            is_eos: false,
            header_packet: Some(VorbisHeaderKind::Comment),
        },
        OggGranulePage {
            stream_serial: 42,
            page_sequence: 2,
            granule_position: -1,
            is_bos: false,
            is_eos: false,
            header_packet: None,
        },
        OggGranulePage {
            stream_serial: 42,
            page_sequence: 3,
            granule_position: 48_000,
            is_bos: false,
            is_eos: false,
            header_packet: None,
        },
        OggGranulePage {
            stream_serial: 42,
            page_sequence: 4,
            granule_position: 96_000,
            is_bos: false,
            is_eos: true,
            header_packet: None,
        },
    ];

    let report = match validate_granule_timeline(&pages, Some(48_000)) {
        Ok(val) => val,
        Err(_) => {
            assert!(false, "预期 Granule 时间线校验通过");
            return;
        }
    };
    assert_eq!(report.stream_serial, 42);
    assert_eq!(report.page_count, 5);
    assert_eq!(report.first_audio_granule, Some(48_000));
    assert_eq!(report.final_granule, 96_000);
    assert!(report.saw_eos);
    assert_eq!(report.total_duration_seconds, Some(2.0));

    assert_eq!(
        validate_granule_timeline(&[], Some(48_000)),
        Err(OggVorbisSpecError::EmptyGranuleTimeline)
    );

    let mut regressed = pages.clone();
    regressed[4].granule_position = 40_000;
    assert_eq!(
        validate_granule_timeline(&regressed, Some(48_000)),
        Err(OggVorbisSpecError::GranuleNotMonotonic {
            previous: 48_000,
            current: 40_000,
            page_sequence: 4,
        })
    );

    let mut bad_header_granule = pages.clone();
    bad_header_granule[1].granule_position = 12;
    assert_eq!(
        validate_granule_timeline(&bad_header_granule, Some(48_000)),
        Err(OggVorbisSpecError::NonZeroHeaderGranule {
            packet_kind: VorbisHeaderKind::Comment,
            granule_position: 12,
        })
    );

    let mut missing_eos = pages.clone();
    missing_eos[4].is_eos = false;
    assert_eq!(
        validate_granule_timeline(&missing_eos, Some(48_000)),
        Err(OggVorbisSpecError::MissingEosFlag)
    );

    let mut after_eos = pages.clone();
    after_eos.push(OggGranulePage {
        stream_serial: 42,
        page_sequence: 5,
        granule_position: 100_000,
        is_bos: false,
        is_eos: true,
        header_packet: None,
    });
    assert_eq!(
        validate_granule_timeline(&after_eos, Some(48_000)),
        Err(OggVorbisSpecError::PageAfterEos { page_sequence: 5 })
    );

    let mut bad_display_err = OggVorbisSpecError::UnexpectedNegativeGranule {
        granule_position: -2,
        page_sequence: 2,
    };
    let mut neg = pages;
    neg[2].granule_position = -2;
    assert_eq!(
        validate_granule_timeline(&neg, None),
        Err(bad_display_err.clone())
    );
    bad_display_err = OggVorbisSpecError::EmptyGranuleTimeline;
    assert!(!bad_display_err.to_string().is_empty());
}
