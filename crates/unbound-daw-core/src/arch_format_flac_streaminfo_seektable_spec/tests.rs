use super::{
    FlacMetadataError, SeekPointSpec, SeekTableSpec, StreamInfoSpec, audit_flac_metadata_blocks,
    validate_md5_length, validate_seek_monotonicity,
};

fn build_streaminfo_bytes(
    min_block: u16,
    max_block: u16,
    sample_rate: u32,
    channels: u8,
    bps: u8,
    total_samples: u64,
    md5: [u8; 16],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(34);
    out.extend_from_slice(&min_block.to_be_bytes());
    out.extend_from_slice(&max_block.to_be_bytes());
    out.extend_from_slice(&[0, 0, 16]);
    out.extend_from_slice(&[0, 16, 0]);
    let packed = (u64::from(sample_rate) << 44)
        | (u64::from(channels - 1) << 41)
        | (u64::from(bps - 1) << 36)
        | total_samples;
    out.extend_from_slice(&packed.to_be_bytes());
    out.extend_from_slice(&md5);
    out
}

fn build_seekpoint_bytes(sample: u64, offset: u64, frame_samples: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(18);
    out.extend_from_slice(&sample.to_be_bytes());
    out.extend_from_slice(&offset.to_be_bytes());
    out.extend_from_slice(&frame_samples.to_be_bytes());
    out
}

#[test]
fn parses_valid_streaminfo() {
    let md5 = [0xAB; 16];
    let bytes = build_streaminfo_bytes(4096, 4096, 48_000, 2, 24, 96_000, md5);
    let parsed = StreamInfoSpec::parse(&bytes);
    assert!(parsed.is_ok());
    if let Ok(info) = parsed {
        assert_eq!(info.min_block_size, 4096);
        assert_eq!(info.max_block_size, 4096);
        assert_eq!(info.sample_rate_hz, 48_000);
        assert_eq!(info.channels, 2);
        assert_eq!(info.bits_per_sample, 24);
        assert_eq!(info.total_samples, 96_000);
        assert!(info.has_known_total_samples());
        assert!(!info.is_md5_unset());
    }
}

#[test]
fn rejects_invalid_streaminfo_length_and_md5() {
    let short = vec![0_u8; 33];
    assert_eq!(
        StreamInfoSpec::parse(&short),
        Err(FlacMetadataError::InvalidStreamInfoLength { actual: 33 })
    );
    assert_eq!(
        validate_md5_length(&[0_u8; 15]),
        Err(FlacMetadataError::InvalidMd5Length { actual: 15 })
    );
    assert!(validate_md5_length(&[0_u8; 16]).is_ok());
}

#[test]
fn validates_streaminfo_bounds() {
    let bad_block = build_streaminfo_bytes(12, 4096, 44_100, 2, 16, 44_100, [0; 16]);
    assert_eq!(
        StreamInfoSpec::parse(&bad_block),
        Err(FlacMetadataError::InvalidBlockSizeRange {
            min_block_size: 12,
            max_block_size: 4096,
        })
    );
    let bad_rate = build_streaminfo_bytes(4096, 4096, 0, 2, 16, 0, [0; 16]);
    assert_eq!(
        StreamInfoSpec::parse(&bad_rate),
        Err(FlacMetadataError::InvalidSampleRate { sample_rate_hz: 0 })
    );
}

#[test]
fn parses_and_indexes_valid_seektable_with_placeholders() {
    let mut raw = Vec::new();
    raw.extend_from_slice(&build_seekpoint_bytes(0, 0, 4096));
    raw.extend_from_slice(&build_seekpoint_bytes(4096, 1024, 4096));
    raw.extend_from_slice(&build_seekpoint_bytes(u64::MAX, 0, 0));

    let table = SeekTableSpec::parse(&raw);
    assert!(table.is_ok());
    if let Ok(parsed) = table {
        assert_eq!(parsed.active_point_count(), 2);
        assert_eq!(parsed.placeholder_count(), 1);
        let idx = parsed.sample_to_offset_index();
        assert_eq!(idx.get(&0), Some(&0));
        assert_eq!(idx.get(&4096), Some(&1024));
        assert_eq!(parsed.unique_offsets().len(), 2);
        assert_eq!(
            parsed.lookup_floor(5000).map(|point| point.stream_offset),
            Some(1024)
        );
    }
}

#[test]
fn rejects_non_monotonic_seek_samples_and_offsets() {
    let dup_sample = vec![
        SeekPointSpec {
            sample_number: 4096,
            stream_offset: 100,
            frame_samples: 1024,
        },
        SeekPointSpec {
            sample_number: 4096,
            stream_offset: 200,
            frame_samples: 1024,
        },
    ];
    assert_eq!(
        validate_seek_monotonicity(&dup_sample),
        Err(FlacMetadataError::NonMonotonicSeekSample {
            index: 1,
            previous: 4096,
            current: 4096,
        })
    );

    let back_offset = vec![
        SeekPointSpec {
            sample_number: 0,
            stream_offset: 500,
            frame_samples: 1024,
        },
        SeekPointSpec {
            sample_number: 1024,
            stream_offset: 400,
            frame_samples: 1024,
        },
    ];
    assert_eq!(
        validate_seek_monotonicity(&back_offset),
        Err(FlacMetadataError::NonMonotonicSeekOffset {
            index: 1,
            previous: 500,
            current: 400,
        })
    );
}

#[test]
fn rejects_placeholder_followed_by_active_and_zero_frame_samples() {
    let after_placeholder = vec![
        SeekPointSpec {
            sample_number: u64::MAX,
            stream_offset: 0,
            frame_samples: 0,
        },
        SeekPointSpec {
            sample_number: 1024,
            stream_offset: 10,
            frame_samples: 1024,
        },
    ];
    assert_eq!(
        validate_seek_monotonicity(&after_placeholder),
        Err(FlacMetadataError::InvalidPlaceholderPlacement { index: 1 })
    );

    let zero_samples = vec![SeekPointSpec {
        sample_number: 0,
        stream_offset: 0,
        frame_samples: 0,
    }];
    assert_eq!(
        validate_seek_monotonicity(&zero_samples),
        Err(FlacMetadataError::ZeroFrameSamples { index: 0 })
    );
}

#[test]
fn rejects_seek_exceeding_total_samples_and_bad_length() {
    let bad_len = vec![0_u8; 17];
    assert_eq!(
        SeekTableSpec::parse(&bad_len),
        Err(FlacMetadataError::InvalidSeekTableLength { actual: 17 })
    );

    let info_bytes = build_streaminfo_bytes(4096, 4096, 44_100, 2, 16, 8192, [0; 16]);
    let mut seek_bytes = Vec::new();
    seek_bytes.extend_from_slice(&build_seekpoint_bytes(0, 0, 4096));
    seek_bytes.extend_from_slice(&build_seekpoint_bytes(4096, 200, 4097));

    let res = audit_flac_metadata_blocks(&[(0, &info_bytes), (3, &seek_bytes)]);
    assert_eq!(
        res,
        Err(FlacMetadataError::SeekRangeExceedsTotal {
            index: 1,
            end_sample: 8193,
            total_samples: 8192,
        })
    );
}

#[test]
fn audits_complete_flac_metadata_sequence() {
    let info_bytes = build_streaminfo_bytes(4096, 4096, 44_100, 2, 16, 12_288, [0x11; 16]);
    let mut seek_bytes = Vec::new();
    seek_bytes.extend_from_slice(&build_seekpoint_bytes(0, 0, 4096));
    seek_bytes.extend_from_slice(&build_seekpoint_bytes(4096, 300, 4096));
    seek_bytes.extend_from_slice(&build_seekpoint_bytes(8192, 650, 4096));
    let padding = [0_u8; 8];

    let report = audit_flac_metadata_blocks(&[(0, &info_bytes), (3, &seek_bytes), (1, &padding)]);
    assert!(report.is_ok());
    if let Ok(audit) = report {
        assert_eq!(audit.total_blocks, 3);
        assert_eq!(audit.active_seek_points, 3);
        assert_eq!(audit.placeholder_seek_points, 0);
        assert!(audit.md5_length_valid);
        assert!(audit.total_samples_known);
        assert_eq!(audit.block_type_counts.get(&0), Some(&1));
        assert_eq!(audit.block_type_counts.get(&3), Some(&1));
        assert_eq!(audit.block_type_counts.get(&1), Some(&1));
    }
}

#[test]
fn rejects_missing_duplicate_or_misordered_blocks() {
    let info_bytes = build_streaminfo_bytes(4096, 4096, 44_100, 2, 16, 4096, [0; 16]);
    let seek_bytes = build_seekpoint_bytes(0, 0, 4096);

    assert_eq!(
        audit_flac_metadata_blocks(&[]),
        Err(FlacMetadataError::MissingStreamInfo)
    );
    assert_eq!(
        audit_flac_metadata_blocks(&[(3, &seek_bytes), (0, &info_bytes)]),
        Err(FlacMetadataError::StreamInfoNotFirst)
    );
    assert_eq!(
        audit_flac_metadata_blocks(&[(0, &info_bytes), (0, &info_bytes)]),
        Err(FlacMetadataError::DuplicateStreamInfo)
    );
    assert_eq!(
        audit_flac_metadata_blocks(&[(0, &info_bytes), (3, &seek_bytes), (3, &seek_bytes)]),
        Err(FlacMetadataError::DuplicateSeekTable)
    );
}
