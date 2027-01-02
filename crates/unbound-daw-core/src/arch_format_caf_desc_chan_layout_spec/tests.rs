use super::{
    CafChanChunk, CafChannelDescription, CafDescChunk, CafLayoutError, CafLayoutMode,
    CafPacketFraming, encode_chan_chunk, encode_desc_chunk, parse_chan_chunk, parse_chan_payload,
    parse_chunk_header, parse_desc_chunk, parse_file_header, validate_desc_and_chan,
};

fn make_stereo_lpcm_desc() -> CafDescChunk {
    CafDescChunk {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 0,
        bytes_per_packet: 6,
        frames_per_packet: 1,
        channels_per_frame: 2,
        bits_per_channel: 24,
    }
}

#[test]
fn file_header_valid_and_invalid() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"caff");
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&0u16.to_be_bytes());
    let header = parse_file_header(&bytes);
    assert!(header.is_ok());
    if let Ok(h) = header {
        assert_eq!(h.file_version, 1);
        assert_eq!(h.file_flags, 0);
    }

    assert!(matches!(
        parse_file_header(b"caff"),
        Err(CafLayoutError::Truncated { .. })
    ));

    let bad_magic = [b'w', b'a', b'v', b'e', 0, 1, 0, 0];
    assert!(matches!(
        parse_file_header(&bad_magic),
        Err(CafLayoutError::InvalidFileMagic { .. })
    ));

    let bad_ver = [b'c', b'a', b'f', b'f', 0, 2, 0, 0];
    assert!(matches!(
        parse_file_header(&bad_ver),
        Err(CafLayoutError::UnsupportedFileVersion { version: 2 })
    ));

    let bad_flags = [b'c', b'a', b'f', b'f', 0, 1, 0, 1];
    assert!(matches!(
        parse_file_header(&bad_flags),
        Err(CafLayoutError::NonZeroFileFlags { flags: 1 })
    ));
}

#[test]
fn chunk_header_rejects_negative_size() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"desc");
    bytes.extend_from_slice(&(-1i64).to_be_bytes());
    assert!(matches!(
        parse_chunk_header(&bytes),
        Err(CafLayoutError::InvalidChunkSize { size: -1, .. })
    ));
}

#[test]
fn desc_roundtrip_and_lpcm_validation() {
    let desc = make_stereo_lpcm_desc();
    let encoded = encode_desc_chunk(&desc);
    assert!(encoded.is_ok());
    if let Ok(buf) = encoded {
        let parsed = parse_desc_chunk(&buf);
        assert_eq!(parsed, Ok(desc));
    }

    assert_eq!(desc.framing(), CafPacketFraming::ConstantBitRate);
    assert!(desc.is_lpcm());
    assert!(!desc.is_lpcm_float());
    assert!(!desc.is_lpcm_little_endian());

    let mut bad_rate = desc;
    bad_rate.sample_rate = f64::NAN;
    assert!(matches!(
        encode_desc_chunk(&bad_rate),
        Err(CafLayoutError::InvalidSampleRate)
    ));

    let mut bad_flags = desc;
    bad_flags.format_flags = 0x8;
    assert!(matches!(
        encode_desc_chunk(&bad_flags),
        Err(CafLayoutError::InvalidLpcmFlags { flags: 0x8 })
    ));

    let mut bad_fpp = desc;
    bad_fpp.frames_per_packet = 2;
    assert!(matches!(
        encode_desc_chunk(&bad_fpp),
        Err(CafLayoutError::InvalidLpcmFramesPerPacket {
            frames_per_packet: 2
        })
    ));

    let mut bad_float_bits = desc;
    bad_float_bits.format_flags = 1;
    bad_float_bits.bits_per_channel = 24;
    assert!(matches!(
        encode_desc_chunk(&bad_float_bits),
        Err(CafLayoutError::InvalidLpcmBitsPerChannel {
            bits_per_channel: 24,
            is_float: true
        })
    ));

    let mut bad_bpp = desc;
    bad_bpp.bytes_per_packet = 4;
    assert!(matches!(
        encode_desc_chunk(&bad_bpp),
        Err(CafLayoutError::InvalidLpcmBytesPerPacket {
            bytes_per_packet: 4,
            min_required: 6
        })
    ));

    let mut bad_align = desc;
    bad_align.bytes_per_packet = 7;
    assert!(matches!(
        encode_desc_chunk(&bad_align),
        Err(CafLayoutError::LpcmPacketAlignmentMismatch {
            bytes_per_packet: 7,
            channels_per_frame: 2
        })
    ));
}

#[test]
fn vbr_non_lpcm_desc_allowed() {
    let aac_desc = CafDescChunk {
        sample_rate: 44_100.0,
        format_id: *b"aac ",
        format_flags: 0,
        bytes_per_packet: 0,
        frames_per_packet: 1024,
        channels_per_frame: 2,
        bits_per_channel: 0,
    };
    assert_eq!(aac_desc.framing(), CafPacketFraming::VariableBitRate);
    let encoded = encode_desc_chunk(&aac_desc);
    assert!(encoded.is_ok());
    if let Ok(buf) = encoded {
        assert_eq!(parse_desc_chunk(&buf), Ok(aac_desc));
    }
}

#[test]
fn chan_named_tag_and_cross_validation() {
    let desc = make_stereo_lpcm_desc();
    let stereo_tag = (101 << 16) | 2;
    let chan = CafChanChunk {
        channel_layout_tag: stereo_tag,
        channel_bitmap: 0,
        descriptions: Vec::new(),
    };
    let encoded = encode_chan_chunk(&chan);
    assert!(encoded.is_ok());
    if let Ok(buf) = encoded {
        let parsed = parse_chan_chunk(&buf);
        assert_eq!(parsed, Ok(chan.clone()));
    }

    let report = validate_desc_and_chan(&desc, &chan);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.format_code, "lpcm");
        assert_eq!(r.layout_mode, CafLayoutMode::NamedTag("Stereo"));
        assert_eq!(r.layout_channel_count, 2);
    }

    let mono_chan = CafChanChunk {
        channel_layout_tag: (100 << 16) | 1,
        channel_bitmap: 0,
        descriptions: Vec::new(),
    };
    assert!(matches!(
        validate_desc_and_chan(&desc, &mono_chan),
        Err(CafLayoutError::ChannelCountMismatch {
            desc_channels: 2,
            layout_channels: 1
        })
    ));
}

#[test]
fn chan_bitmap_and_discrete_modes() {
    let desc_6ch = CafDescChunk {
        sample_rate: 48_000.0,
        format_id: *b"lpcm",
        format_flags: 3,
        bytes_per_packet: 24,
        frames_per_packet: 1,
        channels_per_frame: 6,
        bits_per_channel: 32,
    };
    let bitmap_chan = CafChanChunk {
        channel_layout_tag: 1 << 16,
        channel_bitmap: 0b0011_1111,
        descriptions: Vec::new(),
    };
    let report = validate_desc_and_chan(&desc_6ch, &bitmap_chan);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.layout_mode, CafLayoutMode::ChannelBitmap);
        assert_eq!(r.layout_channel_count, 6);
    }

    let empty_bitmap = CafChanChunk {
        channel_layout_tag: 1 << 16,
        channel_bitmap: 0,
        descriptions: Vec::new(),
    };
    assert!(matches!(
        encode_chan_chunk(&empty_bitmap),
        Err(CafLayoutError::EmptyChannelBitmap)
    ));

    let discrete_chan = CafChanChunk {
        channel_layout_tag: (0x0093 << 16) | 6,
        channel_bitmap: 0,
        descriptions: Vec::new(),
    };
    let discrete_report = validate_desc_and_chan(&desc_6ch, &discrete_chan);
    assert!(discrete_report.is_ok());
    if let Ok(r) = discrete_report {
        assert_eq!(r.layout_mode, CafLayoutMode::DiscreteInOrder);
        assert_eq!(r.layout_channel_count, 6);
    }
}

#[test]
fn chan_descriptions_duplicate_and_non_finite() {
    let desc = make_stereo_lpcm_desc();
    let chan_ok = CafChanChunk {
        channel_layout_tag: 0,
        channel_bitmap: 0,
        descriptions: vec![
            CafChannelDescription {
                channel_label: 1,
                channel_flags: 0,
                coordinates: [-1.0, 0.0, 0.0],
            },
            CafChannelDescription {
                channel_label: 2,
                channel_flags: 0,
                coordinates: [1.0, 0.0, 0.0],
            },
        ],
    };
    let encoded = encode_chan_chunk(&chan_ok);
    assert!(encoded.is_ok());
    if let Ok(buf) = encoded {
        let parsed = parse_chan_chunk(&buf);
        assert_eq!(parsed, Ok(chan_ok.clone()));
    }

    let report = validate_desc_and_chan(&desc, &chan_ok);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.layout_mode, CafLayoutMode::ChannelDescriptions);
        assert_eq!(r.unique_labels.len(), 2);
        assert_eq!(r.label_counts.get(&1), Some(&1));
        assert_eq!(r.label_counts.get(&2), Some(&1));
    }

    let chan_dup = CafChanChunk {
        channel_layout_tag: 0,
        channel_bitmap: 0,
        descriptions: vec![
            CafChannelDescription {
                channel_label: 1,
                channel_flags: 0,
                coordinates: [0.0, 0.0, 0.0],
            },
            CafChannelDescription {
                channel_label: 1,
                channel_flags: 0,
                coordinates: [0.0, 0.0, 0.0],
            },
        ],
    };
    assert!(matches!(
        validate_desc_and_chan(&desc, &chan_dup),
        Err(CafLayoutError::DuplicateChannelLabel { label: 1, count: 2 })
    ));

    let mut bad_payload = Vec::new();
    bad_payload.extend_from_slice(&0u32.to_be_bytes());
    bad_payload.extend_from_slice(&0u32.to_be_bytes());
    bad_payload.extend_from_slice(&1u32.to_be_bytes());
    bad_payload.extend_from_slice(&1u32.to_be_bytes());
    bad_payload.extend_from_slice(&0u32.to_be_bytes());
    bad_payload.extend_from_slice(&f32::INFINITY.to_be_bytes());
    bad_payload.extend_from_slice(&0.0f32.to_be_bytes());
    bad_payload.extend_from_slice(&0.0f32.to_be_bytes());
    assert!(matches!(
        parse_chan_payload(&bad_payload),
        Err(CafLayoutError::NonFiniteCoordinate { index: 0 })
    ));
}
