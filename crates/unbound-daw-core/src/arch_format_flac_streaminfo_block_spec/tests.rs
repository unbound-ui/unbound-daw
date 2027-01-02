use super::{
    FlacSpecError, MetadataBlockKind, StreaminfoBlock, encode_streaminfo_payload,
    flac_streaminfo_limits, parse_flac_magic, parse_flac_metadata_summary,
    parse_flac_streaminfo_prefix, parse_metadata_block_header, parse_streaminfo_payload,
    validate_streaminfo,
};

fn sample_streaminfo() -> StreaminfoBlock {
    StreaminfoBlock {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 1024,
        max_frame_size: 12000,
        sample_rate: 48000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 480000,
        md5_signature: [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF, 0x10, 0x32, 0x54, 0x76, 0x98, 0xBA,
            0xDC, 0xFE,
        ],
    }
}

fn build_prefix(is_last: bool, payload: [u8; 34]) -> Vec<u8> {
    let mut out = Vec::with_capacity(42);
    out.extend_from_slice(b"fLaC");
    out.push(if is_last { 0x80 } else { 0x00 });
    out.extend_from_slice(&[0x00, 0x00, 34]);
    out.extend_from_slice(&payload);
    out
}

#[test]
fn limits_match_flac_spec() {
    let limits = flac_streaminfo_limits();
    assert_eq!(limits.min_block_size, 16);
    assert_eq!(limits.max_block_size, 65535);
    assert_eq!(limits.min_sample_rate, 1);
    assert_eq!(limits.max_sample_rate, 655350);
    assert_eq!(limits.min_channels, 1);
    assert_eq!(limits.max_channels, 8);
    assert_eq!(limits.min_bits_per_sample, 4);
    assert_eq!(limits.max_bits_per_sample, 32);
    assert_eq!(limits.max_total_samples, (1_u64 << 36) - 1);
    assert_eq!(limits.streaminfo_payload_len, 34);
}

#[test]
fn magic_validation_accepts_flac_and_rejects_bad_headers() {
    assert_eq!(parse_flac_magic(b"fLaC"), Ok(()));
    assert_eq!(
        parse_flac_magic(b"fLa"),
        Err(FlacSpecError::InputTooShort {
            required: 4,
            actual: 3,
        })
    );
    assert_eq!(
        parse_flac_magic(b"RIFF"),
        Err(FlacSpecError::InvalidMagicHeader)
    );
}

#[test]
fn metadata_header_parses_last_flag_type_and_length() {
    let header = parse_metadata_block_header(&[0x84, 0x01, 0x02, 0x03]);
    assert!(header.is_ok());
    if let Ok(h) = header {
        assert!(h.is_last);
        assert_eq!(h.raw_type, 4);
        assert_eq!(h.kind, MetadataBlockKind::VorbisComment);
        assert_eq!(h.payload_len, 0x010203);
    }

    assert_eq!(
        parse_metadata_block_header(&[0xFF, 0x00, 0x00, 0x00]),
        Err(FlacSpecError::ForbiddenBlockType)
    );
}

#[test]
fn streaminfo_round_trip_preserves_all_bitfields() {
    let info = sample_streaminfo();
    let encoded = encode_streaminfo_payload(&info);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = parse_streaminfo_payload(&bytes);
        assert_eq!(decoded, Ok(info));
        assert!(info.is_fixed_block_size());
        assert!(info.has_md5_signature());
        assert_eq!(info.bytes_per_sample_container(), 3);
        assert_eq!(info.duration_seconds(), Some(10.0));
    }
}

#[test]
fn streaminfo_rejects_boundary_violations() {
    let mut bad = sample_streaminfo();
    bad.min_block_size = 15;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::BlockSizeBelowMinimum {
            min_block_size: 15,
            max_block_size: 4096,
        })
    );

    let mut bad = sample_streaminfo();
    bad.min_block_size = 8192;
    bad.max_block_size = 4096;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::BlockSizeOrderInvalid {
            min_block_size: 8192,
            max_block_size: 4096,
        })
    );

    let mut bad = sample_streaminfo();
    bad.min_frame_size = 5000;
    bad.max_frame_size = 1000;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::FrameSizeOrderInvalid {
            min_frame_size: 5000,
            max_frame_size: 1000,
        })
    );

    let mut bad = sample_streaminfo();
    bad.sample_rate = 0;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::InvalidSampleRate { sample_rate: 0 })
    );

    let mut bad = sample_streaminfo();
    bad.sample_rate = 655351;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::InvalidSampleRate {
            sample_rate: 655351,
        })
    );

    let mut bad = sample_streaminfo();
    bad.channels = 9;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::InvalidChannels { channels: 9 })
    );

    let mut bad = sample_streaminfo();
    bad.bits_per_sample = 3;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::InvalidBitsPerSample { bits_per_sample: 3 })
    );

    let mut bad = sample_streaminfo();
    bad.total_samples = 1_u64 << 36;
    assert_eq!(
        validate_streaminfo(&bad),
        Err(FlacSpecError::TotalSamplesOverflow {
            total_samples: 1_u64 << 36,
        })
    );
}

#[test]
fn extreme_valid_streaminfo_values_pass() {
    let info = StreaminfoBlock {
        min_block_size: 16,
        max_block_size: 65535,
        min_frame_size: 0,
        max_frame_size: 0x00FF_FFFF,
        sample_rate: 655350,
        channels: 8,
        bits_per_sample: 32,
        total_samples: (1_u64 << 36) - 1,
        md5_signature: [0_u8; 16],
    };
    let encoded = encode_streaminfo_payload(&info);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        let decoded = parse_streaminfo_payload(&bytes);
        assert_eq!(decoded, Ok(info));
        assert!(!info.is_fixed_block_size());
        assert!(!info.has_md5_signature());
        assert_eq!(info.bytes_per_sample_container(), 4);
    }
}

#[test]
fn prefix_and_summary_parse_multiple_blocks_and_reject_duplicate_streaminfo() {
    let encoded = encode_streaminfo_payload(&sample_streaminfo());
    assert!(encoded.is_ok());
    let payload = match encoded {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut stream = build_prefix(false, payload);
    stream.extend_from_slice(&[0x01, 0x00, 0x00, 0x04, 0, 0, 0, 0]);
    stream.extend_from_slice(&[0x84, 0x00, 0x00, 0x02, 0xAA, 0xBB]);

    let summary = parse_flac_metadata_summary(&stream);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.block_counts.get(&0), Some(&1));
        assert_eq!(s.block_counts.get(&1), Some(&1));
        assert_eq!(s.block_counts.get(&4), Some(&1));
        assert!(s.seen_types.contains(&0));
        assert!(s.seen_types.contains(&1));
        assert!(s.seen_types.contains(&4));
    }

    let mut dup_stream = build_prefix(false, payload);
    dup_stream.extend_from_slice(&[0x80, 0x00, 0x00, 34]);
    dup_stream.extend_from_slice(&payload);
    assert_eq!(
        parse_flac_metadata_summary(&dup_stream),
        Err(FlacSpecError::DuplicateStreaminfoBlock)
    );

    let mut bad_first = Vec::new();
    bad_first.extend_from_slice(b"fLaC");
    bad_first.extend_from_slice(&[0x81, 0x00, 0x00, 0x00]);
    assert_eq!(
        parse_flac_streaminfo_prefix(&bad_first),
        Err(FlacSpecError::FirstBlockNotStreaminfo { block_type: 1 })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = FlacSpecError::InvalidMagicHeader.to_string();
    assert!(err.contains("魔数"));
    let err_len = FlacSpecError::InvalidStreaminfoLength { actual: 33 }.to_string();
    assert!(err_len.contains("34"));
}
