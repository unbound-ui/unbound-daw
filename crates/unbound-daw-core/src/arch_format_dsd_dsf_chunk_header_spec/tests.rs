use super::*;

fn sample_stereo_spec() -> DsfChunkHeaderSpec {
    let sample_data_bytes = 2 * 4096;
    let data_chunk_size = 12 + sample_data_bytes;
    let total_file_size = 28 + 52 + data_chunk_size;
    DsfChunkHeaderSpec {
        total_file_size,
        metadata_offset: 0,
        format_version: 1,
        format_id: 0,
        channel_type: DsfChannelType::Stereo,
        channel_count: 2,
        sample_rate: DsfSampleRate::Dsd64,
        bit_order: DsfBitOrder::LsbFirst,
        sample_count_per_channel: 32_768,
        block_size_per_channel: 4096,
        data_chunk_size,
        sample_data_bytes,
    }
}

#[test]
fn roundtrip_valid_stereo_header() {
    let spec = sample_stereo_spec();
    let encoded = match encode_dsf_header(&spec) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(err.to_string().is_empty(), "编码失败: {err}");
            return;
        }
    };
    let parsed = parse_dsf_header(&encoded);
    assert_eq!(parsed, Ok(spec));
}

#[test]
fn actual_file_size_validation_passes_and_rejects_mismatch() {
    let spec = sample_stereo_spec();
    let encoded = match encode_dsf_header(&spec) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(err.to_string().is_empty(), "编码失败: {err}");
            return;
        }
    };
    assert!(parse_dsf_header_with_actual_size(&encoded, spec.total_file_size).is_ok());
    assert_eq!(
        parse_dsf_header_with_actual_size(&encoded, spec.total_file_size + 1),
        Err(DsfHeaderError::TotalFileSizeMismatch {
            declared: spec.total_file_size,
            actual: spec.total_file_size + 1,
        })
    );
}

#[test]
fn rejects_short_buffer_and_bad_magic() {
    assert_eq!(
        parse_dsf_header(&[0u8; 40]),
        Err(DsfHeaderError::BufferTooShort {
            actual: 40,
            expected: 92,
        })
    );

    let spec = sample_stereo_spec();
    let mut bytes = match encode_dsf_header(&spec) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty(), "编码失败: {err}");
            return;
        }
    };
    bytes[0..4].copy_from_slice(b"RIFF");
    assert_eq!(
        parse_dsf_header(&bytes),
        Err(DsfHeaderError::InvalidChunkMagic {
            chunk: "DSD ",
            found: *b"RIFF",
        })
    );
}

#[test]
fn rejects_invalid_chunk_sizes_and_reserved() {
    let spec = sample_stereo_spec();
    let mut bytes = match encode_dsf_header(&spec) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty(), "编码失败: {err}");
            return;
        }
    };
    bytes[4..12].copy_from_slice(&32u64.to_le_bytes());
    assert_eq!(
        parse_dsf_header(&bytes),
        Err(DsfHeaderError::InvalidChunkSize {
            chunk: "DSD ",
            found: 32,
            expected: 28,
        })
    );

    bytes[4..12].copy_from_slice(&28u64.to_le_bytes());
    bytes[32..40].copy_from_slice(&48u64.to_le_bytes());
    assert_eq!(
        parse_dsf_header(&bytes),
        Err(DsfHeaderError::InvalidChunkSize {
            chunk: "fmt ",
            found: 48,
            expected: 52,
        })
    );

    bytes[32..40].copy_from_slice(&52u64.to_le_bytes());
    bytes[76..80].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        parse_dsf_header(&bytes),
        Err(DsfHeaderError::NonZeroReservedField { found: 1 })
    );
}

#[test]
fn rejects_channel_mismatch_rate_and_block_size() {
    let mut spec = sample_stereo_spec();
    spec.channel_type = DsfChannelType::FivePointOne;
    assert_eq!(
        validate_dsf_spec(&spec),
        Err(DsfHeaderError::ChannelCountMismatch {
            channel_type: DsfChannelType::FivePointOne,
            found: 2,
        })
    );

    let mut bad_block = sample_stereo_spec();
    bad_block.block_size_per_channel = 2048;
    assert_eq!(
        validate_dsf_spec(&bad_block),
        Err(DsfHeaderError::InvalidBlockSize { found: 2048 })
    );

    assert!(is_supported_dsf_rate(2_822_400));
    assert!(is_supported_dsf_rate(5_644_800));
    assert!(is_supported_dsf_rate(11_289_600));
    assert!(is_supported_dsf_rate(22_579_200));
    assert!(!is_supported_dsf_rate(48_000));
}

#[test]
fn rejects_unaligned_data_and_overflowing_samples() {
    let mut spec = sample_stereo_spec();
    spec.sample_data_bytes = 4096;
    spec.data_chunk_size = 12 + 4096;
    spec.total_file_size = 92 + 4096;
    assert_eq!(
        validate_dsf_spec(&spec),
        Err(DsfHeaderError::DataChunkAlignmentMismatch {
            data_bytes: 4096,
            stride: 8192,
        })
    );

    let mut over = sample_stereo_spec();
    over.sample_count_per_channel = 40_000;
    assert_eq!(
        validate_dsf_spec(&over),
        Err(DsfHeaderError::SampleCountExceedsDataChunk {
            required_bytes: 16_384,
            available_bytes: 8_192,
        })
    );
}

#[test]
fn metadata_offset_and_summary_metrics() {
    let mut spec = sample_stereo_spec();
    spec.sample_count_per_channel = 16_000;
    spec.total_file_size = 28 + 52 + spec.data_chunk_size + 128;
    spec.metadata_offset = 28 + 52 + spec.data_chunk_size;

    let summary = match build_dsf_summary(&spec) {
        Ok(s) => s,
        Err(err) => {
            assert!(err.to_string().is_empty(), "摘要生成失败: {err}");
            return;
        }
    };
    assert_eq!(summary.blocks_per_channel, 1);
    assert_eq!(summary.expected_data_bytes, 8192);
    assert_eq!(summary.padding_bytes_per_channel, 2096);
    assert!(summary.has_metadata);
    assert_eq!(summary.declared_metadata_span, 128);
    assert_eq!(summary.chunk_layout.len(), 3);
    assert!(summary.validation_tags.contains("含元数据指针"));
    assert!(summary.validation_tags.contains("含尾块填充"));

    spec.metadata_offset = spec.total_file_size + 4;
    assert_eq!(
        validate_dsf_spec(&spec),
        Err(DsfHeaderError::InvalidMetadataOffset {
            offset: spec.total_file_size + 4,
            data_end: 28 + 52 + spec.data_chunk_size,
            total_file_size: spec.total_file_size,
        })
    );
}

#[test]
fn error_messages_are_chinese() {
    let err = DsfHeaderError::InvalidBlockSize { found: 1024 };
    let msg = err.to_string();
    assert!(msg.contains("无效的每声道块尺寸"));
    assert!(msg.contains("4096"));
}

#[test]
fn chunk_id_and_enum_helpers_work() {
    assert_eq!(DsfChunkId::from_bytes(*b"DSD "), Some(DsfChunkId::Dsd));
    assert_eq!(DsfChunkId::from_bytes(*b"fmt "), Some(DsfChunkId::Fmt));
    assert_eq!(DsfChunkId::from_bytes(*b"data"), Some(DsfChunkId::Data));
    assert_eq!(DsfChunkId::from_bytes(*b"id3 "), None);
    assert_eq!(
        DsfBitOrder::from_bits_per_sample(8),
        Some(DsfBitOrder::MsbFirst)
    );
    assert_eq!(DsfSampleRate::Dsd128.multiplier(), 128);
    assert_eq!(DsfChannelType::Stereo.label_zh(), "立体声");
}
