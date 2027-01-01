use super::{
    FlacBlockingStrategy, FlacChannelAssignment, FlacCueIndex, FlacCueSheet, FlacCueTrack,
    FlacFrameHeader, FlacMetadataBlock, FlacMetadataBlockHeader, FlacMetadataBlockType,
    FlacMetadataStream, FlacSeekPoint, FlacSeekTable, FlacSpecError, FlacStreamInfo,
    FlacVorbisComment, decode_flac_utf8_number, encode_flac_utf8_number, flac_crc8, flac_crc16,
    flac_md5, flac_stream_magic, seekpoint_placeholder_sample, verify_frame_crc16,
    verify_stream_md5,
};
use std::collections::{BTreeMap, BTreeSet};

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| format!("操作失败：{}", err))
}

fn must_some<T>(opt: Option<T>, msg: &str) -> Result<T, String> {
    opt.ok_or_else(|| msg.to_string())
}

fn sample_stream_info() -> FlacStreamInfo {
    FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 1024,
        max_frame_size: 16384,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 4_800_000,
        md5_signature: flac_md5(b"unbound-daw-pcm-sample"),
    }
}

#[test]
fn test_magic_and_metadata_block_header_roundtrip() -> Result<(), String> {
    assert_eq!(flac_stream_magic(), *b"fLaC");

    let header = FlacMetadataBlockHeader {
        is_last: true,
        block_type: FlacMetadataBlockType::SeekTable,
        payload_length: 0x12_3456,
    };
    let raw = must_ok(header.encode())?;
    assert_eq!(raw, [0x83, 0x12, 0x34, 0x56]);
    let decoded = must_ok(FlacMetadataBlockHeader::decode(&raw))?;
    assert_eq!(decoded, header);

    let reserved_header = FlacMetadataBlockHeader {
        is_last: false,
        block_type: FlacMetadataBlockType::Reserved(42),
        payload_length: 128,
    };
    let raw_res = must_ok(reserved_header.encode())?;
    assert_eq!(
        must_ok(FlacMetadataBlockHeader::decode(&raw_res))?,
        reserved_header
    );

    assert_eq!(
        FlacMetadataBlockHeader::decode(&[0x00, 0x00]),
        Err(FlacSpecError::TruncatedHeader { actual: 2 })
    );
    assert_eq!(
        FlacMetadataBlockHeader::decode(&[0xFF, 0x00, 0x00, 0x00]),
        Err(FlacSpecError::InvalidBlockType { raw: 127 })
    );
    let overflow_header = FlacMetadataBlockHeader {
        is_last: false,
        block_type: FlacMetadataBlockType::Padding,
        payload_length: 0x0100_0000,
    };
    assert_eq!(
        overflow_header.encode(),
        Err(FlacSpecError::PayloadLengthOverflow {
            length: 0x0100_0000
        })
    );
    Ok(())
}

#[test]
fn test_streaminfo_bit_level_pack_unpack_and_validation() -> Result<(), String> {
    let info = FlacStreamInfo {
        min_block_size: 16,
        max_block_size: 65535,
        min_frame_size: 12,
        max_frame_size: 0x00FF_FFFF,
        sample_rate_hz: 655_350,
        channels: 8,
        bits_per_sample: 32,
        total_samples: 0x000F_FFFF_FFFF,
        md5_signature: [0xAB; 16],
    };
    let encoded = must_ok(info.encode())?;
    assert_eq!(encoded.len(), 34);
    let decoded = must_ok(FlacStreamInfo::decode(&encoded))?;
    assert_eq!(decoded, info);
    assert!(!decoded.is_fixed_block_size());
    assert!(decoded.has_md5_signature());

    let std_info = sample_stream_info();
    assert!(std_info.is_fixed_block_size());
    let dur = must_some(std_info.duration_seconds(), "应计算出时长")?;
    assert!((dur - 100.0).abs() < 1e-9);
    assert_eq!(std_info.uncompressed_pcm_bytes(), Some(4_800_000 * 2 * 3));

    assert_eq!(
        FlacStreamInfo::decode(&[0u8; 33]),
        Err(FlacSpecError::InvalidStreamInfoLength { actual: 33 })
    );

    let mut bad = std_info.clone();
    bad.min_block_size = 8;
    assert!(matches!(
        bad.encode(),
        Err(FlacSpecError::InvalidBlockSizeRange { .. })
    ));

    let mut bad_frame = std_info.clone();
    bad_frame.min_frame_size = 2000;
    bad_frame.max_frame_size = 1000;
    assert!(matches!(
        bad_frame.encode(),
        Err(FlacSpecError::InvalidFrameSizeRange { .. })
    ));

    let mut bad_rate = std_info.clone();
    bad_rate.sample_rate_hz = 0;
    assert_eq!(
        bad_rate.encode(),
        Err(FlacSpecError::InvalidSampleRate { rate: 0 })
    );

    let mut bad_ch = std_info.clone();
    bad_ch.channels = 9;
    assert_eq!(
        bad_ch.encode(),
        Err(FlacSpecError::InvalidChannels { channels: 9 })
    );

    let mut bad_bps = std_info.clone();
    bad_bps.bits_per_sample = 3;
    assert_eq!(
        bad_bps.encode(),
        Err(FlacSpecError::InvalidBitsPerSample { bits: 3 })
    );

    let mut bad_total = std_info;
    bad_total.total_samples = 0x0010_0000_0000;
    assert!(matches!(
        bad_total.encode(),
        Err(FlacSpecError::InvalidTotalSamples { .. })
    ));
    Ok(())
}

#[test]
fn test_seektable_roundtrip_placeholders_and_binary_search() -> Result<(), String> {
    assert_eq!(seekpoint_placeholder_sample(), u64::MAX);

    let table = FlacSeekTable {
        points: vec![
            FlacSeekPoint {
                sample_number: 0,
                stream_offset: 0,
                frame_samples: 4096,
            },
            FlacSeekPoint {
                sample_number: 48_000,
                stream_offset: 100_000,
                frame_samples: 4096,
            },
            FlacSeekPoint {
                sample_number: 96_000,
                stream_offset: 220_000,
                frame_samples: 4096,
            },
            FlacSeekPoint::placeholder(),
            FlacSeekPoint::placeholder(),
        ],
    };

    let bytes = must_ok(table.encode())?;
    assert_eq!(bytes.len(), 5 * 18);
    let decoded = must_ok(FlacSeekTable::decode(&bytes))?;
    assert_eq!(decoded, table);
    assert_eq!(decoded.active_points().len(), 3);
    assert_eq!(decoded.placeholder_count(), 2);

    assert_eq!(decoded.find_preceding_point(48_000), Some(table.points[1]));
    assert_eq!(decoded.find_preceding_point(72_000), Some(table.points[1]));

    let info = sample_stream_info();
    let exact = must_ok(decoded.estimate_seek(48_000, &info, 512, 10_000_512))?;
    assert!(exact.exact_match);
    assert_eq!(exact.estimated_stream_offset, 100_000);
    assert_eq!(exact.estimated_file_offset, 100_512);

    let mid = must_ok(decoded.estimate_seek(72_000, &info, 512, 10_000_512))?;
    assert!(!mid.exact_match);
    assert_eq!(mid.preceding_point, Some(table.points[1]));
    assert_eq!(mid.next_point, Some(table.points[2]));
    assert_eq!(mid.estimated_stream_offset, 160_000);
    assert_eq!(mid.estimated_file_offset, 160_512);

    let bad_order = FlacSeekTable {
        points: vec![
            FlacSeekPoint {
                sample_number: 1000,
                stream_offset: 500,
                frame_samples: 4096,
            },
            FlacSeekPoint {
                sample_number: 1000,
                stream_offset: 600,
                frame_samples: 4096,
            },
        ],
    };
    assert_eq!(
        bad_order.validate(),
        Err(FlacSpecError::SeekTableNotMonotonic { index: 1 })
    );

    let bad_placeholder = FlacSeekTable {
        points: vec![
            FlacSeekPoint::placeholder(),
            FlacSeekPoint {
                sample_number: 100,
                stream_offset: 0,
                frame_samples: 4096,
            },
        ],
    };
    assert_eq!(
        bad_placeholder.validate(),
        Err(FlacSpecError::SeekTablePlaceholderBeforeData { index: 1 })
    );

    assert_eq!(
        FlacSeekTable::decode(&[0u8; 19]),
        Err(FlacSpecError::InvalidSeekTableLength { actual: 19 })
    );
    assert_eq!(
        FlacSeekPoint::decode(&[0u8; 5]),
        Err(FlacSpecError::InvalidSeekPointLength { actual: 5 })
    );
    assert!(matches!(
        decoded.estimate_seek(0, &info, 1000, 500),
        Err(FlacSpecError::InvalidStreamByteRange { .. })
    ));
    Ok(())
}

#[test]
fn test_vorbis_comment_lossless_roundtrip_and_btree_lookup() -> Result<(), String> {
    let mut comment = FlacVorbisComment::new("Unbound-DAW FLAC 编码器");
    must_ok(comment.add_comment("Title", "夜曲"))?;
    must_ok(comment.add_comment("artist", "第一演奏者"))?;
    must_ok(comment.add_comment("ARTIST", "第二演奏者"))?;
    must_ok(comment.add_comment("ALBUM", "无界母带集"))?;

    let raw = must_ok(comment.encode())?;
    let decoded = must_ok(FlacVorbisComment::decode(&raw))?;
    assert_eq!(decoded, comment);

    assert_eq!(decoded.get_first("title"), Some("夜曲"));
    assert_eq!(
        decoded.get_values("ArTiSt"),
        vec!["第一演奏者", "第二演奏者"]
    );

    let normalized: BTreeMap<String, Vec<String>> = decoded.to_normalized_map();
    assert_eq!(
        normalized.get("ARTIST"),
        Some(&vec!["第一演奏者".to_string(), "第二演奏者".to_string()])
    );
    let keys: BTreeSet<String> = decoded.normalized_keys();
    assert!(keys.contains("TITLE"));
    assert!(keys.contains("ALBUM"));

    assert!(matches!(
        comment.add_comment("BAD=KEY", "value"),
        Err(FlacSpecError::InvalidVorbisFieldName { .. })
    ));
    assert!(matches!(
        comment.add_comment("", "value"),
        Err(FlacSpecError::InvalidVorbisFieldName { .. })
    ));

    let mut bad_trailing = raw.clone();
    bad_trailing.push(0x99);
    assert_eq!(
        FlacVorbisComment::decode(&bad_trailing),
        Err(FlacSpecError::VorbisCommentTrailingBytes { remaining: 1 })
    );
    Ok(())
}

#[test]
fn test_cuesheet_roundtrip_and_track_lookup() -> Result<(), String> {
    let sheet = FlacCueSheet {
        media_catalog_number: "1234567890123".to_string(),
        lead_in_samples: 88_200,
        is_compact_disc: true,
        tracks: vec![
            FlacCueTrack {
                offset_samples: 0,
                track_number: 1,
                isrc: "USRC17607839".to_string(),
                is_audio: true,
                pre_emphasis: false,
                indices: vec![
                    FlacCueIndex {
                        offset_samples: 0,
                        index_point_number: 1,
                    },
                    FlacCueIndex {
                        offset_samples: 44_100,
                        index_point_number: 2,
                    },
                ],
            },
            FlacCueTrack {
                offset_samples: 2_646_000,
                track_number: 170,
                isrc: String::new(),
                is_audio: true,
                pre_emphasis: false,
                indices: Vec::new(),
            },
        ],
    };

    let raw = must_ok(sheet.encode())?;
    let decoded = must_ok(FlacCueSheet::decode(&raw))?;
    assert_eq!(decoded, sheet);

    let hit = must_some(decoded.find_track_at_sample(100_000), "应命中第 1 音轨")?;
    assert_eq!(hit.track_number, 1);
    let lead_out = must_some(decoded.find_track_at_sample(2_646_000), "应命中引出轨")?;
    assert_eq!(lead_out.track_number, 170);

    let mut bad_reserved = raw.clone();
    bad_reserved[136] |= 0x01;
    assert_eq!(
        FlacCueSheet::decode(&bad_reserved),
        Err(FlacSpecError::InvalidCueSheetReservedBits)
    );
    Ok(())
}

#[test]
fn test_full_metadata_stream_roundtrip_and_errors() -> Result<(), String> {
    let info = sample_stream_info();
    let mut comment = FlacVorbisComment::new("Unbound-DAW");
    must_ok(comment.add_comment("TITLE", "测试母带"))?;
    let seek = FlacSeekTable {
        points: vec![FlacSeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        }],
    };
    let blocks = vec![
        FlacMetadataBlock::StreamInfo(info.clone()),
        FlacMetadataBlock::SeekTable(seek),
        FlacMetadataBlock::VorbisComment(comment),
        FlacMetadataBlock::Application {
            id: *b"UDAW",
            data: vec![1, 2, 3, 4],
        },
        FlacMetadataBlock::Padding(16),
    ];

    let mut stream_bytes = must_ok(FlacMetadataStream::encode_blocks(&blocks))?;
    let first_frame_pos = stream_bytes.len();
    stream_bytes.extend_from_slice(&[0xFF, 0xF8, 0x69, 0x18]);

    let parsed = must_ok(FlacMetadataStream::decode(&stream_bytes))?;
    assert_eq!(parsed.stream_info, info);
    assert_eq!(parsed.blocks.len(), 5);
    assert_eq!(parsed.first_frame_offset, first_frame_pos);

    assert_eq!(
        FlacMetadataStream::decode(b"RIFF1234"),
        Err(FlacSpecError::InvalidMagic)
    );
    assert_eq!(
        FlacMetadataStream::encode_blocks(&[FlacMetadataBlock::Padding(4)]),
        Err(FlacSpecError::MissingStreamInfoFirst)
    );
    assert_eq!(
        FlacMetadataStream::encode_blocks(&[
            FlacMetadataBlock::StreamInfo(info.clone()),
            FlacMetadataBlock::StreamInfo(info),
        ]),
        Err(FlacSpecError::DuplicateStreamInfo)
    );
    Ok(())
}

#[test]
fn test_crc8_crc16_md5_and_frame_header_sync() -> Result<(), String> {
    assert_eq!(flac_crc8(b"123456789"), 0xF4);
    assert_eq!(flac_crc16(b"123456789"), 0xFEE8);

    assert_eq!(
        flac_md5(b""),
        [
            0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8,
            0x42, 0x7e,
        ]
    );
    assert_eq!(
        flac_md5(b"abc"),
        [
            0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1,
            0x7f, 0x72,
        ]
    );
    let md5_123 = [
        0x25, 0xf9, 0xe7, 0x94, 0x32, 0x3b, 0x45, 0x38, 0x85, 0xf5, 0x18, 0x1f, 0x1b, 0x62, 0x4d,
        0x0b,
    ];
    assert!(verify_stream_md5(b"123456789", &md5_123));
    assert!(!verify_stream_md5(b"123456780", &md5_123));

    for &val in &[
        0u64,
        127,
        128,
        2047,
        65535,
        0x1F_FFFF,
        0x03FF_FFFF,
        0x7FFF_FFFF,
        0x000F_FFFF_FFFF,
    ] {
        let enc = must_ok(encode_flac_utf8_number(val))?;
        let (dec, used) = must_ok(decode_flac_utf8_number(&enc))?;
        assert_eq!(dec, val);
        assert_eq!(used, enc.len());
    }

    let hdr_bytes = must_ok(FlacFrameHeader::build_header_bytes(
        FlacBlockingStrategy::FixedBlockSize,
        4096,
        Some(48_000),
        FlacChannelAssignment::MidSideStereo,
        Some(24),
        1024,
    ))?;
    let parsed_hdr = must_ok(FlacFrameHeader::decode(&hdr_bytes))?;
    assert_eq!(
        parsed_hdr.blocking_strategy,
        FlacBlockingStrategy::FixedBlockSize
    );
    assert_eq!(parsed_hdr.block_size, 4096);
    assert_eq!(parsed_hdr.sample_rate_hz, Some(48_000));
    assert_eq!(
        parsed_hdr.channel_assignment,
        FlacChannelAssignment::MidSideStereo
    );
    assert_eq!(parsed_hdr.bits_per_sample, Some(24));
    assert_eq!(parsed_hdr.frame_or_sample_number, 1024);
    assert_eq!(parsed_hdr.header_len, hdr_bytes.len());

    let mut corrupted_hdr = hdr_bytes.clone();
    if let Some(last) = corrupted_hdr.last_mut() {
        *last ^= 0x01;
    }
    assert!(matches!(
        FlacFrameHeader::decode(&corrupted_hdr),
        Err(FlacSpecError::FrameHeaderCrc8Mismatch { .. })
    ));

    let mut full_frame = hdr_bytes;
    full_frame.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
    let crc16 = flac_crc16(&full_frame);
    full_frame.extend_from_slice(&crc16.to_be_bytes());
    assert!(must_ok(verify_frame_crc16(&full_frame))?);

    full_frame[4] ^= 0xFF;
    assert!(!must_ok(verify_frame_crc16(&full_frame))?);

    assert_eq!(
        verify_frame_crc16(&[0xFF, 0xF8]),
        Err(FlacSpecError::TruncatedFrameForCrc16 { actual: 2 })
    );
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() {
    let errors = [
        FlacSpecError::InvalidMagic,
        FlacSpecError::TruncatedHeader { actual: 1 },
        FlacSpecError::InvalidBlockType { raw: 127 },
        FlacSpecError::MissingStreamInfoFirst,
        FlacSpecError::DuplicateStreamInfo,
        FlacSpecError::MissingLastMetadataBlock,
        FlacSpecError::TruncatedVorbisComment,
        FlacSpecError::TruncatedCueSheet,
        FlacSpecError::InvalidFrameSyncCode,
        FlacSpecError::InvalidFrameReservedBit,
        FlacSpecError::InvalidUtf8CodedNumber,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
