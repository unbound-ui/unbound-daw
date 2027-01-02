use super::{
    CafAudioDescription, CafChannelDescription, CafChunkHeader, CafFileHeader, CafPacketIndex,
    CafPacketTableHeader, CafPacketTableMode, CafSpecError, decode_varint, encode_varint,
    parse_caf_container,
};

fn push_chunk(buf: &mut Vec<u8>, chunk_type: [u8; 4], payload: &[u8]) {
    let header = CafChunkHeader {
        chunk_type,
        chunk_size: payload.len() as i64,
    };
    buf.extend_from_slice(&header.encode());
    buf.extend_from_slice(payload);
}

#[test]
fn varint_roundtrip_and_boundary_cases() {
    let samples = [0u64, 1, 127, 128, 255, 16_383, 16_384, 1_000_000, u64::MAX];
    for value in samples {
        let mut encoded = Vec::new();
        encode_varint(value, &mut encoded);
        let mut cursor = 0;
        let decoded = decode_varint(&encoded, &mut cursor);
        assert_eq!(decoded, Ok(value));
        assert_eq!(cursor, encoded.len());
    }

    let mut cursor = 0;
    assert_eq!(
        decode_varint(&[0x80, 0x01], &mut cursor),
        Err(CafSpecError::VarintNonCanonical)
    );
    cursor = 0;
    assert_eq!(
        decode_varint(&[0x81], &mut cursor),
        Err(CafSpecError::VarintTruncated)
    );
    cursor = 0;
    assert_eq!(
        decode_varint(&[0x82; 10], &mut cursor),
        Err(CafSpecError::VarintOverflow)
    );
}

#[test]
fn parse_vbr_aac_container_with_pakt_and_chan() {
    let mut caf = Vec::new();
    let header = CafFileHeader {
        file_type: *b"caff",
        file_version: 1,
        file_flags: 0,
    };
    caf.extend_from_slice(&header.encode());

    let desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 1024,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    push_chunk(&mut caf, *b"desc", &desc.encode());

    let mut chan = Vec::new();
    chan.extend_from_slice(&0x0065_0002u32.to_be_bytes());
    chan.extend_from_slice(&0u32.to_be_bytes());
    chan.extend_from_slice(&0u32.to_be_bytes());
    push_chunk(&mut caf, *b"chan", &chan);

    let pakt_header = CafPacketTableHeader {
        number_packets: 3,
        number_valid_frames: 2500,
        priming_frames: 200,
        remainder_frames: 372,
    };
    let mut pakt = Vec::new();
    let encoded_pakt_header = pakt_header.encode();
    assert!(encoded_pakt_header.is_ok());
    if let Ok(hdr) = encoded_pakt_header {
        pakt.extend_from_slice(&hdr);
    }
    encode_varint(120, &mut pakt);
    encode_varint(300, &mut pakt);
    encode_varint(85, &mut pakt);
    push_chunk(&mut caf, *b"pakt", &pakt);

    let mut data_payload = Vec::new();
    data_payload.extend_from_slice(&7u32.to_be_bytes());
    data_payload.extend_from_slice(&vec![0xAAu8; 505]);
    push_chunk(&mut caf, *b"data", &data_payload);

    let parsed = parse_caf_container(&caf);
    assert!(parsed.is_ok());
    if let Ok(report) = parsed {
        assert_eq!(report.data_edit_count, 7);
        assert_eq!(report.data_audio_size, Some(505));
        assert!(report.present_chunk_types.contains(b"desc"));
        assert!(report.present_chunk_types.contains(b"pakt"));
        assert!(report.present_chunk_types.contains(b"chan"));
        assert!(report.present_chunk_types.contains(b"data"));
        assert!(report.channel_layout.is_some());
        if let Some(index) = report.packet_index {
            assert_eq!(
                index.mode,
                CafPacketTableMode::VariableBytesFixedFrames {
                    frames_per_packet: 1024
                }
            );
            assert_eq!(index.total_audio_bytes, 505);
            assert_eq!(index.total_encoded_frames, 3072);
            assert_eq!(index.valid_frame_range(), Ok((200, 2700)));
            let p1 = index.find_packet_by_frame(1024);
            assert_eq!(
                p1.map(|e| (e.packet_index, e.byte_offset, e.byte_size)),
                Some((1, 120, 300))
            );
            let p2 = index.find_packet_by_byte_offset(420);
            assert_eq!(
                p2.map(|e| (e.packet_index, e.frame_offset)),
                Some((2, 2048))
            );
            assert_eq!(index.find_packet_by_frame(3072), None);
        }
    }
}

#[test]
fn parse_variable_bytes_and_frames_pakt_index() {
    let desc = CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: *b"opus",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 0,
        channels_per_frame: 1,
        bits_per_channel: 0,
    };
    let pakt_header = CafPacketTableHeader {
        number_packets: 2,
        number_valid_frames: 1400,
        priming_frames: 100,
        remainder_frames: 20,
    };
    let mut payload = Vec::new();
    let encoded_hdr = pakt_header.encode();
    assert!(encoded_hdr.is_ok());
    if let Ok(hdr) = encoded_hdr {
        payload.extend_from_slice(&hdr);
    }
    encode_varint(64, &mut payload);
    encode_varint(960, &mut payload);
    encode_varint(48, &mut payload);
    encode_varint(560, &mut payload);

    let index = CafPacketIndex::parse(&payload, &desc);
    assert!(index.is_ok());
    if let Ok(idx) = index {
        assert_eq!(idx.mode, CafPacketTableMode::VariableBytesAndFrames);
        assert_eq!(idx.total_audio_bytes, 112);
        assert_eq!(idx.total_encoded_frames, 1520);
        assert_eq!(
            idx.find_packet_by_frame(959).map(|e| e.packet_index),
            Some(0)
        );
        assert_eq!(
            idx.find_packet_by_frame(960).map(|e| e.packet_index),
            Some(1)
        );
    }
}

#[test]
fn channel_descriptions_and_bitmap_validation() {
    let mut caf = Vec::new();
    caf.extend_from_slice(
        &CafFileHeader {
            file_type: *b"caff",
            file_version: 1,
            file_flags: 0,
        }
        .encode(),
    );
    let desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 3,
        bytes_per_packet: 8,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 32,
    };
    push_chunk(&mut caf, *b"desc", &desc.encode());

    let mut chan = Vec::new();
    chan.extend_from_slice(&0u32.to_be_bytes());
    chan.extend_from_slice(&0u32.to_be_bytes());
    chan.extend_from_slice(&2u32.to_be_bytes());
    chan.extend_from_slice(
        &CafChannelDescription {
            channel_label: 1,
            channel_flags: 0,
            coordinates: [-30.0, 0.0, 1.0],
        }
        .encode(),
    );
    chan.extend_from_slice(
        &CafChannelDescription {
            channel_label: 2,
            channel_flags: 0,
            coordinates: [30.0, 0.0, 1.0],
        }
        .encode(),
    );
    push_chunk(&mut caf, *b"chan", &chan);

    let mut data_payload = Vec::new();
    data_payload.extend_from_slice(&0u32.to_be_bytes());
    data_payload.extend_from_slice(&[0u8; 16]);
    push_chunk(&mut caf, *b"data", &data_payload);

    let parsed = parse_caf_container(&caf);
    assert!(parsed.is_ok());
    if let Ok(report) = parsed {
        assert!(report.description.lpcm_is_float());
        assert!(report.description.lpcm_is_little_endian());
        assert_eq!(report.channel_layout.map(|c| c.descriptions.len()), Some(2));
    }
}

#[test]
fn rejects_invalid_container_rules() {
    let mut caf_no_desc_first = Vec::new();
    caf_no_desc_first.extend_from_slice(
        &CafFileHeader {
            file_type: *b"caff",
            file_version: 1,
            file_flags: 0,
        }
        .encode(),
    );
    push_chunk(&mut caf_no_desc_first, *b"free", &[0u8; 4]);
    assert_eq!(
        parse_caf_container(&caf_no_desc_first),
        Err(CafSpecError::FirstChunkNotDesc(*b"free"))
    );

    let mut caf_missing_pakt = Vec::new();
    caf_missing_pakt.extend_from_slice(
        &CafFileHeader {
            file_type: *b"caff",
            file_version: 1,
            file_flags: 0,
        }
        .encode(),
    );
    let vbr_desc = CafAudioDescription {
        sample_rate: 44_100.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 1024,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    push_chunk(&mut caf_missing_pakt, *b"desc", &vbr_desc.encode());
    push_chunk(&mut caf_missing_pakt, *b"data", &[0u8; 4]);
    assert_eq!(
        parse_caf_container(&caf_missing_pakt),
        Err(CafSpecError::MissingRequiredChunk(*b"pakt"))
    );

    let mut caf_undetermined_free = Vec::new();
    caf_undetermined_free.extend_from_slice(
        &CafFileHeader {
            file_type: *b"caff",
            file_version: 1,
            file_flags: 0,
        }
        .encode(),
    );
    push_chunk(&mut caf_undetermined_free, *b"desc", &vbr_desc.encode());
    caf_undetermined_free.extend_from_slice(
        &CafChunkHeader {
            chunk_type: *b"free",
            chunk_size: -1,
        }
        .encode(),
    );
    assert_eq!(
        parse_caf_container(&caf_undetermined_free),
        Err(CafSpecError::UndeterminedSizeNotTrailingData(*b"free"))
    );
}
