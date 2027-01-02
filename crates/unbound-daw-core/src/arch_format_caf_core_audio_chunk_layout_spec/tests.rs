use super::{
    CafAudioDescription, CafChunkHeader, CafChunkKind, CafPacketTableHeader,
    CafPacketTableStreamer, CafSpecError, encode_ber_u64, parse_caf_container, parse_chan_chunk,
    parse_chunk_header, parse_data_chunk_header, parse_desc_chunk, parse_file_header,
    parse_pakt_header, validate_caf_chunk_catalog,
};

fn build_file_header(magic: [u8; 4], version: u16, flags: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(8);
    out.extend_from_slice(&magic);
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&flags.to_be_bytes());
    out
}

fn push_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], size_override: Option<i64>, payload: &[u8]) {
    let size = size_override.unwrap_or(payload.len() as i64);
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(payload);
}

fn build_desc_payload(
    sample_rate: f64,
    format_id: [u8; 4],
    format_flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    channels_per_frame: u32,
    bits_per_channel: u32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&sample_rate.to_be_bytes());
    out.extend_from_slice(&format_id);
    out.extend_from_slice(&format_flags.to_be_bytes());
    out.extend_from_slice(&bytes_per_packet.to_be_bytes());
    out.extend_from_slice(&frames_per_packet.to_be_bytes());
    out.extend_from_slice(&channels_per_frame.to_be_bytes());
    out.extend_from_slice(&bits_per_channel.to_be_bytes());
    out
}

fn build_data_payload(edit_count: u32, audio_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + audio_bytes.len());
    out.extend_from_slice(&edit_count.to_be_bytes());
    out.extend_from_slice(audio_bytes);
    out
}

fn build_pakt_payload(
    number_packets: i64,
    number_valid_frames: i64,
    priming_frames: i32,
    remainder_frames: i32,
    entries: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + entries.len());
    out.extend_from_slice(&number_packets.to_be_bytes());
    out.extend_from_slice(&number_valid_frames.to_be_bytes());
    out.extend_from_slice(&priming_frames.to_be_bytes());
    out.extend_from_slice(&remainder_frames.to_be_bytes());
    out.extend_from_slice(entries);
    out
}

fn build_chan_payload(tag: u32, bitmap: u32, descriptions: &[(u32, u32, [f32; 3])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + descriptions.len() * 20);
    out.extend_from_slice(&tag.to_be_bytes());
    out.extend_from_slice(&bitmap.to_be_bytes());
    out.extend_from_slice(&(descriptions.len() as u32).to_be_bytes());
    for (label, flags, coords) in descriptions {
        out.extend_from_slice(&label.to_be_bytes());
        out.extend_from_slice(&flags.to_be_bytes());
        for coord in coords {
            out.extend_from_slice(&coord.to_be_bytes());
        }
    }
    out
}

#[test]
fn parse_file_header_valid_and_errors() -> Result<(), String> {
    let valid = build_file_header(*b"caff", 1, 0);
    let header = parse_file_header(&valid).map_err(|e| e.to_string())?;
    assert_eq!(header.file_type, *b"caff");
    assert_eq!(header.version, 1);
    assert_eq!(header.flags, 0);

    assert_eq!(
        parse_file_header(&valid[..4]),
        Err(CafSpecError::TruncatedHeader {
            expected: 8,
            actual: 4,
        })
    );
    let bad_magic = build_file_header(*b"RIFF", 1, 0);
    assert_eq!(
        parse_file_header(&bad_magic),
        Err(CafSpecError::InvalidMagic { found: *b"RIFF" })
    );
    let bad_ver = build_file_header(*b"caff", 2, 0);
    assert_eq!(
        parse_file_header(&bad_ver),
        Err(CafSpecError::UnsupportedVersion { version: 2 })
    );
    let bad_flags = build_file_header(*b"caff", 1, 1);
    assert_eq!(
        parse_file_header(&bad_flags),
        Err(CafSpecError::NonZeroFileFlags { flags: 1 })
    );
    Ok(())
}

#[test]
fn parse_chunk_header_handles_64bit_and_unknown_data_size() -> Result<(), String> {
    let mut raw = Vec::new();
    raw.extend_from_slice(b"data");
    raw.extend_from_slice(&(-1i64).to_be_bytes());
    let header = parse_chunk_header(&raw, 40).map_err(|e| e.to_string())?;
    assert_eq!(header.kind, CafChunkKind::Data);
    assert!(header.is_unknown_size());
    assert_eq!(header.payload_len(), None);
    assert_eq!(header.next_chunk_offset().map_err(|e| e.to_string())?, None);

    let mut bad_unknown = Vec::new();
    bad_unknown.extend_from_slice(b"desc");
    bad_unknown.extend_from_slice(&(-1i64).to_be_bytes());
    assert_eq!(
        parse_chunk_header(&bad_unknown, 8),
        Err(CafSpecError::UnknownSizeNotAllowed {
            chunk_type: *b"desc",
        })
    );

    let mut bad_neg = Vec::new();
    bad_neg.extend_from_slice(b"free");
    bad_neg.extend_from_slice(&(-2i64).to_be_bytes());
    assert_eq!(
        parse_chunk_header(&bad_neg, 8),
        Err(CafSpecError::InvalidChunkSize {
            chunk_type: *b"free",
            size: -2,
        })
    );
    Ok(())
}

#[test]
fn parse_desc_and_lpcm_flags() -> Result<(), String> {
    let payload = build_desc_payload(48_000.0, *b"lpcm", 0x03, 8, 1, 2, 32);
    let desc = parse_desc_chunk(&payload).map_err(|e| e.to_string())?;
    assert_eq!(desc.sample_rate, 48_000.0);
    assert!(desc.is_lpcm());
    assert!(desc.is_float_lpcm());
    assert!(desc.is_little_endian_lpcm());
    assert!(!desc.requires_packet_table());

    let nan_payload = build_desc_payload(f64::NAN, *b"lpcm", 0, 4, 1, 2, 16);
    assert!(matches!(
        parse_desc_chunk(&nan_payload),
        Err(CafSpecError::InvalidSampleRate { .. })
    ));

    let zero_ch = build_desc_payload(44_100.0, *b"lpcm", 0, 4, 1, 0, 16);
    assert_eq!(
        parse_desc_chunk(&zero_ch),
        Err(CafSpecError::ZeroChannelsPerFrame)
    );

    let zero_bits = build_desc_payload(44_100.0, *b"lpcm", 0, 4, 1, 2, 0);
    assert_eq!(
        parse_desc_chunk(&zero_bits),
        Err(CafSpecError::ZeroLpcmBitsPerChannel)
    );
    Ok(())
}

#[test]
fn streaming_packet_table_vbr_across_split_boundaries() -> Result<(), String> {
    let desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 1024,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    let header = CafPacketTableHeader {
        number_packets: 3,
        number_valid_frames: 2048,
        priming_frames: 512,
        remainder_frames: 512,
    };
    let mut ber_buf = Vec::new();
    encode_ber_u64(300, &mut ber_buf);
    encode_ber_u64(128, &mut ber_buf);
    encode_ber_u64(4096, &mut ber_buf);

    let mut streamer = CafPacketTableStreamer::new(header, &desc);
    let mut decoded = Vec::new();
    for single in ber_buf.chunks(1) {
        let batch = streamer.push_bytes(single).map_err(|e| e.to_string())?;
        decoded.extend(batch);
    }
    assert_eq!(decoded.len(), 3);
    assert_eq!(decoded[0].byte_size, 300);
    assert_eq!(decoded[0].data_offset, 0);
    assert_eq!(decoded[1].byte_size, 128);
    assert_eq!(decoded[1].data_offset, 300);
    assert_eq!(decoded[2].byte_size, 4096);
    assert_eq!(decoded[2].data_offset, 428);

    let summary = streamer.finish(Some(4524)).map_err(|e| e.to_string())?;
    assert_eq!(summary.packets_decoded, 3);
    assert_eq!(summary.total_bytes, 4524);
    assert_eq!(summary.total_frames, 3072);
    Ok(())
}

#[test]
fn streaming_packet_table_vbr_and_vfp_pairs_and_errors() -> Result<(), String> {
    let desc = CafAudioDescription {
        sample_rate: 48_000.0,
        format_id: *b"opus",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 0,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    let header = CafPacketTableHeader {
        number_packets: 2,
        number_valid_frames: 1440,
        priming_frames: 0,
        remainder_frames: 0,
    };
    let mut ber_buf = Vec::new();
    encode_ber_u64(90, &mut ber_buf);
    encode_ber_u64(480, &mut ber_buf);
    encode_ber_u64(160, &mut ber_buf);
    encode_ber_u64(960, &mut ber_buf);

    let mut streamer = CafPacketTableStreamer::new(header, &desc);
    let entries = streamer.push_bytes(&ber_buf).map_err(|e| e.to_string())?;
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].frame_count, 480);
    assert_eq!(entries[1].frame_count, 960);
    let summary = streamer.finish(Some(250)).map_err(|e| e.to_string())?;
    assert_eq!(summary.total_bytes, 250);

    let mut truncated = CafPacketTableStreamer::new(header, &desc);
    let _ = truncated.push_bytes(&[0x81]).map_err(|e| e.to_string())?;
    assert_eq!(
        truncated.finish(None),
        Err(CafSpecError::BerTruncated { packet_index: 0 })
    );

    let mut too_small_data = CafPacketTableStreamer::new(header, &desc);
    let _ = too_small_data
        .push_bytes(&ber_buf)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        too_small_data.finish(Some(100)),
        Err(CafSpecError::PacketByteTotalExceedsData {
            packet_bytes: 250,
            data_bytes: 100,
        })
    );
    Ok(())
}

#[test]
fn parse_chan_tag_bitmap_and_descriptions() -> Result<(), String> {
    let desc = parse_desc_chunk(&build_desc_payload(48_000.0, *b"lpcm", 0, 4, 1, 2, 16))
        .map_err(|e| e.to_string())?;

    let stereo_tag_payload = build_chan_payload(0x0065_0002, 0, &[]);
    let layout = parse_chan_chunk(&stereo_tag_payload, &desc).map_err(|e| e.to_string())?;
    assert_eq!(layout.layout_tag, 0x0065_0002);

    let bitmap_payload = build_chan_payload(0x0001_0000, 0x03, &[]);
    let bitmap_layout = parse_chan_chunk(&bitmap_payload, &desc).map_err(|e| e.to_string())?;
    assert_eq!(bitmap_layout.channel_bitmap, 0x03);

    let desc_payload =
        build_chan_payload(0, 0, &[(1, 0, [-1.0, 0.0, 0.0]), (2, 0, [1.0, 0.0, 0.0])]);
    let desc_layout = parse_chan_chunk(&desc_payload, &desc).map_err(|e| e.to_string())?;
    assert_eq!(desc_layout.descriptions.len(), 2);

    let bad_tag = build_chan_payload(0x0064_0001, 0, &[]);
    assert_eq!(
        parse_chan_chunk(&bad_tag, &desc),
        Err(CafSpecError::ChanLayoutCountMismatch {
            tag: 0x0064_0001,
            expected_channels: 2,
            actual_channels: 1,
        })
    );

    let bad_bitmap = build_chan_payload(0x0001_0000, 0x07, &[]);
    assert_eq!(
        parse_chan_chunk(&bad_bitmap, &desc),
        Err(CafSpecError::ChanBitmapCountMismatch {
            bitmap: 0x07,
            expected_channels: 2,
            actual_channels: 3,
        })
    );

    let nan_coord = build_chan_payload(
        0,
        0,
        &[(1, 0, [f32::NAN, 0.0, 0.0]), (2, 0, [1.0, 0.0, 0.0])],
    );
    assert_eq!(
        parse_chan_chunk(&nan_coord, &desc),
        Err(CafSpecError::InvalidChannelCoordinate { index: 0, axis: 0 })
    );
    Ok(())
}

#[test]
fn parse_full_caf_container_with_all_core_chunks() -> Result<(), String> {
    let mut file = build_file_header(*b"caff", 1, 0);
    let desc = build_desc_payload(48_000.0, *b"aac ", 0, 0, 1024, 2, 0);
    push_chunk(&mut file, *b"desc", None, &desc);

    let chan = build_chan_payload(0x0065_0002, 0, &[]);
    push_chunk(&mut file, *b"chan", None, &chan);

    let mut packet_bytes = Vec::new();
    encode_ber_u64(4, &mut packet_bytes);
    encode_ber_u64(6, &mut packet_bytes);
    let pakt = build_pakt_payload(2, 1800, 124, 124, &packet_bytes);
    push_chunk(&mut file, *b"pakt", None, &pakt);

    push_chunk(&mut file, *b"free", None, &[0u8; 4]);

    let data = build_data_payload(3, &[0xAAu8; 10]);
    push_chunk(&mut file, *b"data", Some(-1), &data);

    let summary = parse_caf_container(&file).map_err(|e| e.to_string())?;
    assert_eq!(summary.description.channels_per_frame, 2);
    assert_eq!(summary.data.edit_count, 3);
    assert_eq!(summary.data.audio_data_len, Some(10));
    assert!(summary.has_unknown_size_data);
    assert_eq!(summary.seen_order.len(), 5);
    assert_eq!(summary.chunk_counts.get(b"desc"), Some(&1usize));
    assert_eq!(summary.chunk_counts.get(b"free"), Some(&1usize));

    let pakt_summary = summary
        .packet_table
        .ok_or_else(|| "缺少包表摘要".to_string())?;
    assert_eq!(pakt_summary.packets_decoded, 2);
    assert_eq!(pakt_summary.total_bytes, 10);
    assert_eq!(pakt_summary.total_frames, 2048);
    Ok(())
}

#[test]
fn container_rejects_misordered_duplicate_and_trailing_chunks() -> Result<(), String> {
    let mut wrong_first = build_file_header(*b"caff", 1, 0);
    push_chunk(&mut wrong_first, *b"free", None, &[]);
    assert_eq!(
        parse_caf_container(&wrong_first),
        Err(CafSpecError::FirstChunkNotDesc { found: *b"free" })
    );

    let mut missing_pakt = build_file_header(*b"caff", 1, 0);
    let vbr_desc = build_desc_payload(48_000.0, *b"aac ", 0, 0, 1024, 2, 0);
    push_chunk(&mut missing_pakt, *b"desc", None, &vbr_desc);
    let data = build_data_payload(0, &[1, 2, 3, 4]);
    push_chunk(&mut missing_pakt, *b"data", None, &data);
    assert_eq!(
        parse_caf_container(&missing_pakt),
        Err(CafSpecError::MissingPaktChunk)
    );

    let mut after_unknown = build_file_header(*b"caff", 1, 0);
    let lpcm_desc = build_desc_payload(48_000.0, *b"lpcm", 0, 4, 1, 2, 16);
    push_chunk(&mut after_unknown, *b"desc", None, &lpcm_desc);
    push_chunk(&mut after_unknown, *b"data", Some(-1), &data);
    assert!(parse_caf_container(&after_unknown).is_ok());

    let headers = [
        CafChunkHeader {
            chunk_type: *b"desc",
            kind: CafChunkKind::Desc,
            raw_size: 32,
            header_offset: 8,
            payload_offset: 20,
        },
        CafChunkHeader {
            chunk_type: *b"data",
            kind: CafChunkKind::Data,
            raw_size: -1,
            header_offset: 52,
            payload_offset: 64,
        },
        CafChunkHeader {
            chunk_type: *b"free",
            kind: CafChunkKind::Other(*b"free"),
            raw_size: 0,
            header_offset: 72,
            payload_offset: 84,
        },
    ];
    assert_eq!(
        validate_caf_chunk_catalog(&headers),
        Err(CafSpecError::ChunkAfterUnknownSizeData {
            offset: 72,
            chunk_type: *b"free",
        })
    );

    let bad_pakt = build_pakt_payload(-1, 0, 0, 0, &[]);
    assert_eq!(
        parse_pakt_header(&bad_pakt),
        Err(CafSpecError::NegativePaktCount {
            field: "mNumberPackets",
            value: -1,
        })
    );

    assert_eq!(
        parse_data_chunk_header(&[0, 1], 20, 2),
        Err(CafSpecError::InvalidDataSize { actual: 2 })
    );
    Ok(())
}
