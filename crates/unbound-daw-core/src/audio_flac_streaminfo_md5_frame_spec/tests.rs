use super::{
    BlockingStrategy, ChannelAssignment, FlacStreaminfoError, MetadataBlockHeader,
    MetadataBlockType, StreaminfoBlock, audit_streaminfo_and_frames, check_stream_marker,
    compute_crc8, compute_crc16, compute_md5, constant_time_eq_16, decode_utf8_coded_number,
    encode_streaminfo_prefix, encode_utf8_coded_number, format_md5_hex, pack_i32_pcm_le,
    parse_frame_header, parse_md5_hex, parse_streaminfo_prefix, verify_frame_crc16,
};

fn sample_streaminfo() -> StreaminfoBlock {
    StreaminfoBlock {
        min_block_size: 1024,
        max_block_size: 4096,
        min_frame_size: 64,
        max_frame_size: 8192,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 480_000,
        md5_signature: [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ],
    }
}

#[test]
fn streaminfo_roundtrip_and_prefix() -> Result<(), FlacStreaminfoError> {
    let original = sample_streaminfo();
    let encoded = original.encode()?;
    let decoded = StreaminfoBlock::decode(&encoded)?;
    assert_eq!(original, decoded);
    assert!(!decoded.is_md5_unset());
    assert_eq!(decoded.md5_hex(), "0123456789abcdef1032547698badcfe");
    assert_eq!(decoded.duration_seconds(), Some(10.0));

    let prefix = encode_streaminfo_prefix(&original, false)?;
    check_stream_marker(&prefix)?;
    let (header, parsed) = parse_streaminfo_prefix(&prefix)?;
    assert!(!header.is_last);
    assert_eq!(header.block_type, MetadataBlockType::Streaminfo);
    assert_eq!(header.length, 34);
    assert_eq!(parsed, original);
    Ok(())
}

#[test]
fn streaminfo_validation_rejects_boundaries() {
    let mut bad_bs = sample_streaminfo();
    bad_bs.min_block_size = 15;
    assert!(matches!(
        bad_bs.validate(),
        Err(FlacStreaminfoError::InvalidBlockSizeRange { min: 15, max: 4096 })
    ));

    let mut bad_fs = sample_streaminfo();
    bad_fs.min_frame_size = 9000;
    bad_fs.max_frame_size = 8000;
    assert!(matches!(
        bad_fs.validate(),
        Err(FlacStreaminfoError::InvalidFrameSizeRange {
            min: 9000,
            max: 8000
        })
    ));

    let mut bad_sr = sample_streaminfo();
    bad_sr.sample_rate_hz = 0;
    assert!(matches!(
        bad_sr.validate(),
        Err(FlacStreaminfoError::InvalidSampleRate { sample_rate_hz: 0 })
    ));

    let mut bad_ch = sample_streaminfo();
    bad_ch.channels = 9;
    assert!(matches!(
        bad_ch.validate(),
        Err(FlacStreaminfoError::InvalidChannelCount { channels: 9 })
    ));

    let mut bad_bps = sample_streaminfo();
    bad_bps.bits_per_sample = 3;
    assert!(matches!(
        bad_bps.validate(),
        Err(FlacStreaminfoError::InvalidBitsPerSample { bits_per_sample: 3 })
    ));

    let mut bad_ts = sample_streaminfo();
    bad_ts.total_samples = 1u64 << 36;
    assert!(matches!(
        bad_ts.validate(),
        Err(FlacStreaminfoError::TotalSamplesOverflow { .. })
    ));
}

#[test]
fn metadata_block_header_roundtrip_and_display() -> Result<(), FlacStreaminfoError> {
    for raw in 0u8..=6u8 {
        let bt = MetadataBlockType::from_raw(raw)?;
        assert_eq!(bt.to_raw(), raw);
        assert!(!bt.display_zh().is_empty());
        assert_eq!(format!("{bt}"), bt.display_zh());
        let hdr = MetadataBlockHeader {
            is_last: raw == 6,
            block_type: bt,
            length: 0x0012_3456,
        };
        let enc = hdr.encode()?;
        let dec = MetadataBlockHeader::decode(&enc)?;
        assert_eq!(dec, hdr);
    }
    assert!(matches!(
        MetadataBlockType::from_raw(127),
        Err(FlacStreaminfoError::ReservedMetadataBlockType { raw_type: 127 })
    ));
    let too_big = MetadataBlockHeader {
        is_last: true,
        block_type: MetadataBlockType::Padding,
        length: 0x0100_0000,
    };
    assert!(matches!(
        too_big.encode(),
        Err(FlacStreaminfoError::InvalidMetadataLength { .. })
    ));
    Ok(())
}

#[test]
fn md5_rfc1321_vectors_and_pcm_verification() -> Result<(), FlacStreaminfoError> {
    let cases = [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        (
            "abcdefghijklmnopqrstuvwxyz",
            "c3fcd3d76192e4007dfb496cca67e13b",
        ),
    ];
    for (input, expected_hex) in cases {
        let digest = compute_md5(input.as_bytes());
        assert_eq!(format_md5_hex(&digest), expected_hex);
        let parsed = parse_md5_hex(expected_hex)?;
        assert!(constant_time_eq_16(&digest, &parsed));
    }

    let pcm = pack_i32_pcm_le(&[0, 127, -128, 1024], 16)?;
    assert_eq!(pcm.len(), 8);
    let mut si = sample_streaminfo();
    si.bits_per_sample = 16;
    si.md5_signature = compute_md5(&pcm);
    assert!(si.verify_pcm_md5(&pcm)?);

    let mut wrong_pcm = pcm.clone();
    wrong_pcm[0] ^= 0x01;
    assert!(matches!(
        si.verify_pcm_md5(&wrong_pcm),
        Err(FlacStreaminfoError::Md5Mismatch { .. })
    ));

    si.md5_signature = [0u8; 16];
    assert!(!si.verify_pcm_md5(&pcm)?);
    assert_eq!(si.duration_seconds(), Some(10.0));
    si.total_samples = 0;
    assert_eq!(si.duration_seconds(), None);
    Ok(())
}

#[test]
fn utf8_coded_number_roundtrip_and_limits() -> Result<(), FlacStreaminfoError> {
    let values = [
        0u64,
        1,
        127,
        128,
        2047,
        2048,
        65_535,
        1_000_000,
        0x000F_FFFF_FFFF,
    ];
    for val in values {
        let enc = encode_utf8_coded_number(val)?;
        let (dec, consumed) = decode_utf8_coded_number(&enc)?;
        assert_eq!(dec, val);
        assert_eq!(consumed, enc.len());
    }
    assert!(matches!(
        encode_utf8_coded_number(1u64 << 36),
        Err(FlacStreaminfoError::Utf8CodedNumberOverflow { .. })
    ));
    assert!(matches!(
        decode_utf8_coded_number(&[0xFF]),
        Err(FlacStreaminfoError::InvalidUtf8CodedNumber)
    ));
    Ok(())
}

#[test]
fn frame_header_crc8_crc16_and_audit() -> Result<(), FlacStreaminfoError> {
    let mut raw_header = vec![0xFFu8, 0xF8, 0xC9, 0x18, 0x05];
    raw_header.push(compute_crc8(&raw_header));
    let header = parse_frame_header(&raw_header)?;
    assert_eq!(header.blocking_strategy, BlockingStrategy::FixedBlockSize);
    assert_eq!(format!("{}", header.blocking_strategy), "固定块大小");
    assert_eq!(header.block_size, 4096);
    assert_eq!(header.sample_rate_hz, Some(44_100));
    assert_eq!(
        header.channel_assignment,
        ChannelAssignment::Independent { channels: 2 }
    );
    assert_eq!(format!("{}", header.channel_assignment), "独立双声道");
    assert_eq!(header.bits_per_sample, Some(16));
    assert_eq!(header.coded_number, 5);
    assert_eq!(header.header_len, raw_header.len());

    let mut frame_bytes = raw_header.clone();
    frame_bytes.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]);
    let crc16 = compute_crc16(&frame_bytes);
    frame_bytes.extend_from_slice(&crc16.to_be_bytes());
    assert_eq!(verify_frame_crc16(&frame_bytes)?, crc16);

    let mut corrupted_header = raw_header.clone();
    corrupted_header[4] ^= 0x01;
    assert!(matches!(
        parse_frame_header(&corrupted_header),
        Err(FlacStreaminfoError::FrameHeaderCrc8Mismatch { .. })
    ));

    let mut corrupted_frame = frame_bytes.clone();
    corrupted_frame[6] ^= 0x80;
    assert!(matches!(
        verify_frame_crc16(&corrupted_frame),
        Err(FlacStreaminfoError::FrameFooterCrc16Mismatch { .. })
    ));

    let mut si = sample_streaminfo();
    si.sample_rate_hz = 44_100;
    si.bits_per_sample = 16;
    let audit1 = audit_streaminfo_and_frames(&si, &[header])?;
    let audit2 = audit_streaminfo_and_frames(&si, &[header])?;
    assert_eq!(audit1, audit2);
    assert_eq!(audit1.frame_count, 1);
    assert_eq!(audit1.block_size_histogram.get(&4096), Some(&1));

    let mismatch_si = sample_streaminfo();
    assert!(matches!(
        audit_streaminfo_and_frames(&mismatch_si, &[header]),
        Err(FlacStreaminfoError::FrameStreaminfoMismatch { .. })
    ));
    Ok(())
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let err = FlacStreaminfoError::InvalidStreamMarker;
    assert!(err.message_zh().contains("FLAC"));
    assert_eq!(format!("{err}"), err.message_zh());
    let err2 = FlacStreaminfoError::ReservedFrameBitSet;
    assert_eq!(err2.message_zh(), "帧头保留位必须为 0");
    let err3 = FlacStreaminfoError::InvalidMd5Hex {
        detail: "测试详情".to_string(),
    };
    assert!(err3.message_zh().contains("MD5 十六进制字符串无效"));
}
