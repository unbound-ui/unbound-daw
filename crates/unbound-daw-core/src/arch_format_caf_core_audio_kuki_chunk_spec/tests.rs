use super::{
    CafAudioDescription, CafChunkType, CafCodecKind, CafPacketTableHeader, CafParseError,
    build_caf_chunk, build_caf_header, build_caf_unbounded_data_chunk, caf_file_magic,
    caf_supported_version, decode_vlq_u64, encode_caf_data, encode_caf_desc, encode_caf_pakt,
    encode_vlq_u64, parse_caf_container, validate_caf_magic_and_chunks,
};

fn sample_aac_desc() -> CafAudioDescription {
    CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 0,
        channels_per_frame: 2,
        bits_per_channel: 0,
    }
}

fn sample_lpcm_desc() -> CafAudioDescription {
    CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: *b"lpcm",
        format_flags: 0,
        bytes_per_packet: 4,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 16,
    }
}

fn make_opus_kuki() -> Vec<u8> {
    let mut kuki = Vec::with_capacity(19);
    kuki.extend_from_slice(b"OpusHead");
    kuki.extend_from_slice(&[1, 2, 0x38, 0x01, 0x80, 0xBB, 0x00, 0x00, 0x00, 0x00, 0x00]);
    kuki
}

#[test]
fn test_vlq_roundtrip_and_boundaries() {
    let samples = [
        0u64,
        1,
        127,
        128,
        16_383,
        16_384,
        2_097_151,
        1_000_000_000,
        u32::MAX as u64,
    ];
    for val in samples {
        let mut encoded = Vec::new();
        encode_vlq_u64(val, &mut encoded);
        let mut cursor = 0usize;
        let decoded = decode_vlq_u64(&encoded, &mut cursor);
        assert_eq!(decoded, Ok(val));
        assert_eq!(cursor, encoded.len());
    }
}

#[test]
fn test_vlq_rejects_truncated_and_overflow() {
    let mut cursor = 0usize;
    assert_eq!(
        decode_vlq_u64(&[0x81, 0x82], &mut cursor),
        Err(CafParseError::VlqTruncated)
    );

    let too_long = [0x81u8; 11];
    let mut cursor2 = 0usize;
    assert_eq!(
        decode_vlq_u64(&too_long, &mut cursor2),
        Err(CafParseError::VlqOverflow)
    );
}

#[test]
fn test_valid_lpcm_container_with_unbounded_data() {
    let mut buf = Vec::new();
    build_caf_header(caf_supported_version(), 0, &mut buf);
    assert_eq!(&buf[0..4], &caf_file_magic());
    let desc_payload = encode_caf_desc(&sample_lpcm_desc());
    build_caf_chunk(*b"desc", &desc_payload, &mut buf);
    let audio = [0u8; 16];
    build_caf_unbounded_data_chunk(3, &audio, &mut buf);

    let report = validate_caf_magic_and_chunks(&buf);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.chunk_count, 2);
        assert!(!r.has_kuki);
        assert!(!r.has_pakt);
        assert!(r.data_is_unbounded);
        assert!(r.chunk_tags.contains("desc"));
        assert!(r.chunk_tags.contains("data"));
    }
}

#[test]
fn test_valid_aac_container_with_kuki_pakt_and_seek() {
    let desc = sample_aac_desc();
    let pakt_header = CafPacketTableHeader {
        number_packets: 3,
        number_valid_frames: 2560,
        priming_frames: 512,
        remainder_frames: 0,
    };
    let entries = [(120u64, 1024u64), (135u64, 1024u64), (95u64, 1024u64)];
    let total_audio = 120usize + 135 + 95;
    let mut buf = Vec::new();
    build_caf_header(1, 0, &mut buf);
    build_caf_chunk(*b"desc", &encode_caf_desc(&desc), &mut buf);
    build_caf_chunk(*b"kuki", &[0x03, 0x19, 0x00, 0x01], &mut buf);
    build_caf_chunk(
        *b"pakt",
        &encode_caf_pakt(&pakt_header, &desc, &entries),
        &mut buf,
    );
    let audio = vec![0xAAu8; total_audio];
    build_caf_chunk(*b"data", &encode_caf_data(1, &audio), &mut buf);

    let spec = parse_caf_container(&buf);
    assert!(spec.is_ok());
    if let Ok(s) = spec {
        assert_eq!(s.desc.codec_kind(), CafCodecKind::Aac);
        assert_eq!(s.chunks.len(), 4);
        assert_eq!(s.chunks[0].chunk_type, CafChunkType::Desc);
        assert_eq!(
            s.kuki.as_ref().map(|k| k.signature_tag.as_str()),
            Some("ESDS")
        );
        let seek0 = s.resolve_frame_offset(0);
        assert!(seek0.is_ok());
        if let Ok(res) = seek0 {
            assert_eq!(res.packet_index, 0);
            assert_eq!(res.relative_audio_offset, 0);
            assert_eq!(res.frame_offset_in_packet, 512);
        }
        let seek1 = s.resolve_frame_offset(1000);
        assert!(seek1.is_ok());
        if let Ok(res) = seek1 {
            assert_eq!(res.packet_index, 1);
            assert_eq!(res.relative_audio_offset, 120);
            assert_eq!(res.packet_size_bytes, 135);
            assert_eq!(res.frame_offset_in_packet, 488);
        }
        assert_eq!(
            s.resolve_frame_offset(2560),
            Err(CafParseError::FrameOutOfRange {
                frame: 2560,
                valid_frames: 2560,
            })
        );
    }
}

#[test]
fn test_codec_kuki_magic_validation_opus_flac_alac() {
    let opus_desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"opus",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 960,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    let mut opus_buf = Vec::new();
    build_caf_header(1, 0, &mut opus_buf);
    build_caf_chunk(*b"desc", &encode_caf_desc(&opus_desc), &mut opus_buf);
    build_caf_chunk(*b"kuki", &make_opus_kuki(), &mut opus_buf);
    let pakt_hdr = CafPacketTableHeader {
        number_packets: 1,
        number_valid_frames: 960,
        priming_frames: 0,
        remainder_frames: 0,
    };
    build_caf_chunk(
        *b"pakt",
        &encode_caf_pakt(&pakt_hdr, &opus_desc, &[(64, 960)]),
        &mut opus_buf,
    );
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 64]), &mut opus_buf);
    let parsed_opus = parse_caf_container(&opus_buf);
    assert!(parsed_opus.is_ok());
    if let Ok(s) = parsed_opus {
        assert_eq!(
            s.kuki.as_ref().map(|k| k.signature_tag.as_str()),
            Some("OpusHead")
        );
    }

    let mut bad_flac = Vec::new();
    let flac_desc = CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: *b"flac",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 4096,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    build_caf_header(1, 0, &mut bad_flac);
    build_caf_chunk(*b"desc", &encode_caf_desc(&flac_desc), &mut bad_flac);
    build_caf_chunk(*b"kuki", b"BAD!", &mut bad_flac);
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 8]), &mut bad_flac);
    assert!(matches!(
        parse_caf_container(&bad_flac),
        Err(CafParseError::InvalidKukiMagic { .. })
    ));

    let mut bad_alac = Vec::new();
    let alac_desc = CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: *b"alac",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 4096,
        channels_per_frame: 2,
        bits_per_channel: 16,
    };
    build_caf_header(1, 0, &mut bad_alac);
    build_caf_chunk(*b"desc", &encode_caf_desc(&alac_desc), &mut bad_alac);
    build_caf_chunk(*b"kuki", &[0u8; 10], &mut bad_alac);
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 8]), &mut bad_alac);
    assert!(matches!(
        parse_caf_container(&bad_alac),
        Err(CafParseError::InvalidKukiMagic { .. })
    ));
}

#[test]
fn test_rejects_invalid_magic_version_and_chunk_order() {
    let mut bad_magic = Vec::new();
    bad_magic.extend_from_slice(b"RIFF");
    bad_magic.extend_from_slice(&1u16.to_be_bytes());
    bad_magic.extend_from_slice(&0u16.to_be_bytes());
    assert!(matches!(
        parse_caf_container(&bad_magic),
        Err(CafParseError::InvalidMagic { .. })
    ));

    let mut bad_ver = Vec::new();
    build_caf_header(2, 0, &mut bad_ver);
    assert_eq!(
        parse_caf_container(&bad_ver),
        Err(CafParseError::UnsupportedVersion { version: 2 })
    );

    let mut wrong_first = Vec::new();
    build_caf_header(1, 0, &mut wrong_first);
    build_caf_chunk(*b"free", &[0u8; 4], &mut wrong_first);
    assert_eq!(
        parse_caf_container(&wrong_first),
        Err(CafParseError::FirstChunkNotDesc { found: *b"free" })
    );
}

#[test]
fn test_rejects_unbounded_non_data_and_overflow_sizes() {
    let mut bad_unbounded = Vec::new();
    build_caf_header(1, 0, &mut bad_unbounded);
    build_caf_chunk(
        *b"desc",
        &encode_caf_desc(&sample_lpcm_desc()),
        &mut bad_unbounded,
    );
    bad_unbounded.extend_from_slice(b"free");
    bad_unbounded.extend_from_slice(&(-1i64).to_be_bytes());
    assert_eq!(
        parse_caf_container(&bad_unbounded),
        Err(CafParseError::UnboundedChunkNotAllowed { chunk: *b"free" })
    );

    let mut neg_size = Vec::new();
    build_caf_header(1, 0, &mut neg_size);
    build_caf_chunk(
        *b"desc",
        &encode_caf_desc(&sample_lpcm_desc()),
        &mut neg_size,
    );
    neg_size.extend_from_slice(b"free");
    neg_size.extend_from_slice(&(-42i64).to_be_bytes());
    assert_eq!(
        parse_caf_container(&neg_size),
        Err(CafParseError::NegativeChunkSize {
            chunk: *b"free",
            size: -42,
        })
    );

    let mut overflow_size = Vec::new();
    build_caf_header(1, 0, &mut overflow_size);
    build_caf_chunk(
        *b"desc",
        &encode_caf_desc(&sample_lpcm_desc()),
        &mut overflow_size,
    );
    overflow_size.extend_from_slice(b"data");
    overflow_size.extend_from_slice(&i64::MAX.to_be_bytes());
    assert!(matches!(
        parse_caf_container(&overflow_size),
        Err(CafParseError::ChunkOutOfBounds { .. })
    ));
}

#[test]
fn test_rejects_pakt_exceeding_data_and_missing_required_chunks() {
    let desc = sample_aac_desc();
    let pakt_header = CafPacketTableHeader {
        number_packets: 1,
        number_valid_frames: 1024,
        priming_frames: 0,
        remainder_frames: 0,
    };
    let mut buf = Vec::new();
    build_caf_header(1, 0, &mut buf);
    build_caf_chunk(*b"desc", &encode_caf_desc(&desc), &mut buf);
    build_caf_chunk(*b"kuki", &[0x11, 0x90], &mut buf);
    build_caf_chunk(
        *b"pakt",
        &encode_caf_pakt(&pakt_header, &desc, &[(500, 1024)]),
        &mut buf,
    );
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 100]), &mut buf);
    assert_eq!(
        parse_caf_container(&buf),
        Err(CafParseError::PaktExceedsDataPayload {
            pakt_total_bytes: 500,
            data_audio_bytes: 100,
        })
    );

    let mut missing_pakt = Vec::new();
    build_caf_header(1, 0, &mut missing_pakt);
    build_caf_chunk(*b"desc", &encode_caf_desc(&desc), &mut missing_pakt);
    build_caf_chunk(*b"kuki", &[0x11, 0x90], &mut missing_pakt);
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 16]), &mut missing_pakt);
    assert_eq!(
        parse_caf_container(&missing_pakt),
        Err(CafParseError::MissingPacketTableForVariableCodec)
    );

    let mut missing_kuki = Vec::new();
    build_caf_header(1, 0, &mut missing_kuki);
    build_caf_chunk(*b"desc", &encode_caf_desc(&desc), &mut missing_kuki);
    build_caf_chunk(
        *b"pakt",
        &encode_caf_pakt(&pakt_header, &desc, &[(16, 1024)]),
        &mut missing_kuki,
    );
    build_caf_chunk(*b"data", &encode_caf_data(0, &[0u8; 16]), &mut missing_kuki);
    assert_eq!(
        parse_caf_container(&missing_kuki),
        Err(CafParseError::MissingMagicCookieForCodec { codec: *b"aac " })
    );
}
