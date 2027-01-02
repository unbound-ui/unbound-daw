use super::{
    CafAudioDescription, CafChunkSpan, CafValidationError, decode_caf_varint, encode_caf_varint,
    parse_and_validate_packet_table, parse_data_layout, parse_desc_payload, parse_file_header,
    validate_caf_bytes,
};

fn build_header(version: u16, flags: u16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"caff");
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&flags.to_be_bytes());
    out
}

fn push_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], declared_size: i64, payload: &[u8]) {
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(&declared_size.to_be_bytes());
    out.extend_from_slice(payload);
}

fn build_desc_payload(
    sample_rate: f64,
    format_id: &[u8; 4],
    format_flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    channels_per_frame: u32,
    bits_per_channel: u32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&sample_rate.to_be_bytes());
    out.extend_from_slice(format_id);
    out.extend_from_slice(&format_flags.to_be_bytes());
    out.extend_from_slice(&bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&frames_per_packet.to_be_bytes());
    out.extend_from_slice(&channels_per_frame.to_be_bytes());
    out.extend_from_slice(&bits_per_channel.to_be_bytes());
    out
}

fn build_pakt_payload(
    num_packets: i64,
    num_valid_frames: i64,
    priming: i32,
    remainder: i32,
    body: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + body.len());
    out.extend_from_slice(&num_packets.to_be_bytes());
    out.extend_from_slice(&num_valid_frames.to_be_bytes());
    out.extend_from_slice(&priming.to_be_bytes());
    out.extend_from_slice(&remainder.to_be_bytes());
    out.extend_from_slice(body);
    out
}

fn build_data_payload(edit_count: u32, audio_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + audio_len);
    out.extend_from_slice(&edit_count.to_be_bytes());
    out.resize(4 + audio_len, 0x11);
    out
}

#[test]
fn valid_lpcm_cbr_without_pakt() {
    let mut caf = build_header(1, 0);
    let desc = build_desc_payload(48_000.0, b"lpcm", 0, 4, 1, 2, 16);
    push_chunk(&mut caf, b"desc", desc.len() as i64, &desc);
    let data = build_data_payload(3, 16);
    push_chunk(&mut caf, b"data", data.len() as i64, &data);

    let parsed = validate_caf_bytes(&caf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.header.file_version, 1);
        assert!(spec.desc.is_cbr());
        assert!(!spec.desc.requires_packet_table());
        assert_eq!(spec.data.edit_count, 3);
        assert_eq!(spec.data.audio_data_size, 16);
        assert!(spec.packet_table.is_none());
    }
}

#[test]
fn valid_vbr_with_pakt_and_frame_seek() {
    let mut caf = build_header(1, 0);
    let desc = build_desc_payload(44_100.0, b"aac ", 0, 0, 1024, 2, 0);
    push_chunk(&mut caf, b"desc", desc.len() as i64, &desc);

    let mut body = Vec::new();
    encode_caf_varint(120, &mut body);
    encode_caf_varint(300, &mut body);
    encode_caf_varint(80, &mut body);
    let pakt = build_pakt_payload(3, 2500, 100, 472, &body);
    push_chunk(&mut caf, b"pakt", pakt.len() as i64, &pakt);

    let data = build_data_payload(0, 500);
    push_chunk(&mut caf, b"data", -1, &data);

    let parsed = validate_caf_bytes(&caf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert!(spec.desc.is_vbr());
        assert!(spec.data.is_indefinite);
        assert_eq!(spec.data.audio_data_size, 500);
        if let Some(table) = spec.packet_table {
            assert_eq!(table.number_packets, 3);
            assert_eq!(table.total_packet_bytes, 500);
            assert_eq!(table.total_encoded_frames, 3072);

            let first = table.seek_valid_frame(0);
            assert!(first.is_ok());
            if let Ok(loc) = first {
                assert_eq!(loc.packet_index, 0);
                assert_eq!(loc.packet_byte_offset, 0);
                assert_eq!(loc.frame_offset_in_packet, 100);
            }

            let second = table.seek_valid_frame(924);
            assert!(second.is_ok());
            if let Ok(loc) = second {
                assert_eq!(loc.packet_index, 1);
                assert_eq!(loc.packet_byte_offset, 120);
                assert_eq!(loc.packet_byte_size, 300);
                assert_eq!(loc.frame_offset_in_packet, 0);
            }

            let out_of_range = table.seek_valid_frame(2500);
            assert!(matches!(
                out_of_range,
                Err(CafValidationError::FrameOutOfRange { .. })
            ));
        } else {
            assert!(false);
        }
    }
}

#[test]
fn valid_vbr_and_vfp_packet_table() {
    let mut caf = build_header(1, 0);
    let desc = build_desc_payload(48_000.0, b"opus", 0, 0, 0, 2, 0);
    push_chunk(&mut caf, b"desc", desc.len() as i64, &desc);

    let mut body = Vec::new();
    encode_caf_varint(60, &mut body);
    encode_caf_varint(960, &mut body);
    encode_caf_varint(150, &mut body);
    encode_caf_varint(1920, &mut body);
    let pakt = build_pakt_payload(2, 2800, 80, 0, &body);
    push_chunk(&mut caf, b"pakt", pakt.len() as i64, &pakt);

    let data = build_data_payload(1, 210);
    push_chunk(&mut caf, b"data", data.len() as i64, &data);

    let parsed = validate_caf_bytes(&caf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert!(spec.desc.is_vbr());
        assert!(spec.desc.is_vfp());
        if let Some(table) = spec.packet_table {
            assert_eq!(table.entries[0].frame_count, 960);
            assert_eq!(table.entries[1].byte_offset, 60);
            assert_eq!(table.entries[1].start_frame, 960);
            assert_eq!(table.packet_byte_starts.len(), 2);
        }
    }
}

#[test]
fn reject_varint_roundtrip_and_overflow() {
    let values = [0u64, 1, 127, 128, 16_383, 16_384, u32::MAX as u64, u64::MAX];
    for expected in values {
        let mut buf = Vec::new();
        encode_caf_varint(expected, &mut buf);
        let mut off = 0usize;
        let decoded = decode_caf_varint(&buf, &mut off);
        assert_eq!(decoded, Ok(expected));
        assert_eq!(off, buf.len());
    }

    let overflow = [0x82u8, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00];
    let mut off = 0usize;
    assert!(matches!(
        decode_caf_varint(&overflow, &mut off),
        Err(CafValidationError::VarintOverflow { .. })
    ));

    let truncated = [0x81u8, 0x82];
    let mut off_t = 0usize;
    assert!(matches!(
        decode_caf_varint(&truncated, &mut off_t),
        Err(CafValidationError::VarintTruncated { .. })
    ));
}

#[test]
fn reject_invalid_header_and_chunk_rules() {
    assert!(matches!(
        parse_file_header(b"caff"),
        Err(CafValidationError::TruncatedFileHeader { .. })
    ));

    let bad_version = build_header(2, 0);
    assert!(matches!(
        parse_file_header(&bad_version),
        Err(CafValidationError::UnsupportedVersion { version: 2 })
    ));

    let mut wrong_first = build_header(1, 0);
    let data = build_data_payload(0, 8);
    push_chunk(&mut wrong_first, b"data", data.len() as i64, &data);
    assert!(matches!(
        validate_caf_bytes(&wrong_first),
        Err(CafValidationError::FirstChunkNotDesc { .. })
    ));

    let mut neg_non_data = build_header(1, 0);
    let desc = build_desc_payload(48_000.0, b"lpcm", 0, 4, 1, 2, 16);
    push_chunk(&mut neg_non_data, b"desc", -1, &desc);
    assert!(matches!(
        validate_caf_bytes(&neg_non_data),
        Err(CafValidationError::NegativeChunkSize { .. })
    ));
}

#[test]
fn reject_packet_bounds_and_frame_sum_mismatch() {
    let desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 1024,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    let span = CafChunkSpan {
        chunk_type: *b"data",
        header_offset: 0,
        payload_offset: 0,
        declared_size: 104,
        resolved_size: 104,
    };
    let mut data_bytes = Vec::new();
    data_bytes.extend_from_slice(&0u32.to_be_bytes());
    data_bytes.resize(104, 0);
    let layout = parse_data_layout(&span, &data_bytes);
    assert!(layout.is_ok());
    if let Ok(data_layout) = layout {
        let mut body_exceed = Vec::new();
        encode_caf_varint(60, &mut body_exceed);
        encode_caf_varint(50, &mut body_exceed);
        let pakt_exceed = build_pakt_payload(2, 2048, 0, 0, &body_exceed);
        assert!(matches!(
            parse_and_validate_packet_table(&pakt_exceed, &desc, &data_layout),
            Err(CafValidationError::PacketExceedsDataBounds { .. })
        ));

        let mut body_mismatch = Vec::new();
        encode_caf_varint(40, &mut body_mismatch);
        encode_caf_varint(40, &mut body_mismatch);
        let pakt_mismatch = build_pakt_payload(2, 2000, 0, 0, &body_mismatch);
        assert!(matches!(
            parse_and_validate_packet_table(&pakt_mismatch, &desc, &data_layout),
            Err(CafValidationError::PacketFrameSumMismatch { .. })
        ));

        let mut body_trailing = Vec::new();
        encode_caf_varint(40, &mut body_trailing);
        encode_caf_varint(40, &mut body_trailing);
        body_trailing.push(0x01);
        let pakt_trailing = build_pakt_payload(2, 2048, 0, 0, &body_trailing);
        assert!(matches!(
            parse_and_validate_packet_table(&pakt_trailing, &desc, &data_layout),
            Err(CafValidationError::TrailingPacketTableBytes { remaining: 1 })
        ));
    }
}

#[test]
fn reject_missing_pakt_for_vbr_and_invalid_desc() {
    let mut missing_pakt = build_header(1, 0);
    let desc = build_desc_payload(44_100.0, b"aac ", 0, 0, 1024, 2, 0);
    push_chunk(&mut missing_pakt, b"desc", desc.len() as i64, &desc);
    let data = build_data_payload(0, 64);
    push_chunk(&mut missing_pakt, b"data", data.len() as i64, &data);
    assert!(matches!(
        validate_caf_bytes(&missing_pakt),
        Err(CafValidationError::MissingRequiredPacketTable)
    ));

    let bad_sr = build_desc_payload(f64::NAN, b"lpcm", 0, 4, 1, 2, 16);
    assert!(matches!(
        parse_desc_payload(&bad_sr),
        Err(CafValidationError::InvalidSampleRate { .. })
    ));

    let bad_lpcm = build_desc_payload(48_000.0, b"lpcm", 0, 0, 1, 2, 16);
    assert!(matches!(
        parse_desc_payload(&bad_lpcm),
        Err(CafValidationError::InvalidLpcmLayout { .. })
    ));
}

#[test]
fn reject_cbr_with_non_empty_pakt_body() {
    let mut caf = build_header(1, 0);
    let desc = build_desc_payload(48_000.0, b"lpcm", 0, 4, 1, 2, 16);
    push_chunk(&mut caf, b"desc", desc.len() as i64, &desc);
    let pakt = build_pakt_payload(4, 4, 0, 0, &[1u8]);
    push_chunk(&mut caf, b"pakt", pakt.len() as i64, &pakt);
    let data = build_data_payload(0, 16);
    push_chunk(&mut caf, b"data", data.len() as i64, &data);

    assert!(matches!(
        validate_caf_bytes(&caf),
        Err(CafValidationError::NonZeroPacketTableBodyForCbr { body_len: 1 })
    ));
}
