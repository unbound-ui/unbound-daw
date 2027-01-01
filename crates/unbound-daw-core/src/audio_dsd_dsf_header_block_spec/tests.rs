use super::{
    DsdSampleRate, DsfBitOrder, DsfChannelLayout, DsfChannelRole, DsfDataChunkHeader, DsfDsdChunk,
    DsfFileHeader, DsfFmtChunk, DsfMetadataRegion, DsfSpecError, block_size_per_channel,
    data_header_size, dsd_chunk_size, fmt_chunk_size, parse_id3v2_header, total_header_size,
};

#[test]
fn spec_constants_match_dsf_layout() {
    assert_eq!(dsd_chunk_size(), 28);
    assert_eq!(fmt_chunk_size(), 52);
    assert_eq!(data_header_size(), 12);
    assert_eq!(total_header_size(), 92);
    assert_eq!(block_size_per_channel(), 4096);
}

#[test]
fn dsd_sample_rates_and_multipliers_roundtrip() -> Result<(), DsfSpecError> {
    let cases = [
        (DsdSampleRate::Dsd64, 2_822_400u32, 64u32, 352_800u32),
        (DsdSampleRate::Dsd128, 5_644_800u32, 128u32, 705_600u32),
        (DsdSampleRate::Dsd256, 11_289_600u32, 256u32, 1_411_200u32),
        (DsdSampleRate::Dsd512, 22_579_200u32, 512u32, 2_822_400u32),
    ];
    for (rate, hz, mult, byte_rate) in cases {
        assert_eq!(DsdSampleRate::from_hz(hz)?, rate);
        assert_eq!(rate.hz(), hz);
        assert_eq!(rate.base_44100_multiplier(), mult);
        assert_eq!(rate.bytes_per_second_per_channel(), byte_rate);
    }
    assert_eq!(
        DsdSampleRate::from_hz(48_000),
        Err(DsfSpecError::UnsupportedSampleRate { hz: 48_000 })
    );
    Ok(())
}

#[test]
fn channel_layout_mapping_and_roles_cover_all_seven_types() -> Result<(), DsfSpecError> {
    let cases = [
        (1u32, DsfChannelLayout::Mono, 1u32, DsfChannelRole::Center),
        (
            2u32,
            DsfChannelLayout::Stereo,
            2u32,
            DsfChannelRole::FrontLeft,
        ),
        (
            3u32,
            DsfChannelLayout::ThreeChannels,
            3u32,
            DsfChannelRole::FrontLeft,
        ),
        (
            4u32,
            DsfChannelLayout::Quad,
            4u32,
            DsfChannelRole::FrontLeft,
        ),
        (
            5u32,
            DsfChannelLayout::FourChannels,
            4u32,
            DsfChannelRole::FrontLeft,
        ),
        (
            6u32,
            DsfChannelLayout::FiveChannels,
            5u32,
            DsfChannelRole::FrontLeft,
        ),
        (
            7u32,
            DsfChannelLayout::FivePointOne,
            6u32,
            DsfChannelRole::FrontLeft,
        ),
    ];
    for (code, layout, count, first_role) in cases {
        let parsed = DsfChannelLayout::from_channel_type_code(code)?;
        assert_eq!(parsed, layout);
        assert_eq!(parsed.channel_type_code(), code);
        assert_eq!(parsed.channel_count(), count);
        let roles = parsed.channel_roles();
        assert_eq!(roles.len(), count as usize);
        assert_eq!(roles[0], first_role);
    }
    assert_eq!(
        DsfChannelLayout::FivePointOne.channel_roles()[3],
        DsfChannelRole::LowFrequency
    );
    assert_eq!(
        DsfChannelLayout::from_channel_type_code(0),
        Err(DsfSpecError::InvalidChannelType { channel_type: 0 })
    );
    assert_eq!(
        DsfChannelLayout::from_channel_type_code(8),
        Err(DsfSpecError::InvalidChannelType { channel_type: 8 })
    );
    Ok(())
}

#[test]
fn bit_order_extraction_and_reversal() -> Result<(), DsfSpecError> {
    assert_eq!(
        DsfBitOrder::from_bits_per_sample_code(1)?,
        DsfBitOrder::LsbFirst
    );
    assert_eq!(
        DsfBitOrder::from_bits_per_sample_code(8)?,
        DsfBitOrder::MsbFirst
    );
    assert_eq!(DsfBitOrder::LsbFirst.bits_per_sample_code(), 1);
    assert_eq!(DsfBitOrder::MsbFirst.bits_per_sample_code(), 8);
    assert_eq!(
        DsfBitOrder::from_bits_per_sample_code(4),
        Err(DsfSpecError::InvalidBitOrderCode { bits_per_sample: 4 })
    );

    let byte = 0b1011_0001u8;
    assert!(DsfBitOrder::LsbFirst.extract_sample_bit(byte, 0)?);
    assert!(!DsfBitOrder::LsbFirst.extract_sample_bit(byte, 1)?);
    assert!(DsfBitOrder::LsbFirst.extract_sample_bit(byte, 7)?);
    assert!(DsfBitOrder::MsbFirst.extract_sample_bit(byte, 0)?);
    assert!(!DsfBitOrder::MsbFirst.extract_sample_bit(byte, 1)?);
    assert!(DsfBitOrder::MsbFirst.extract_sample_bit(byte, 7)?);

    assert_eq!(
        DsfBitOrder::LsbFirst.physical_bit_shift(8),
        Err(DsfSpecError::BitIndexOutOfRange { bit_index: 8 })
    );
    assert_eq!(
        DsfBitOrder::convert_byte_to_order(
            0b1010_0001,
            DsfBitOrder::LsbFirst,
            DsfBitOrder::MsbFirst
        ),
        0b1000_0101
    );
    assert_eq!(
        DsfBitOrder::convert_byte_to_order(
            0b1010_0001,
            DsfBitOrder::LsbFirst,
            DsfBitOrder::LsbFirst
        ),
        0b1010_0001
    );
    Ok(())
}

#[test]
fn full_three_chunk_header_encode_decode_roundtrip() -> Result<(), DsfSpecError> {
    let fmt = DsfFmtChunk::new(
        DsfChannelLayout::Stereo,
        DsdSampleRate::Dsd128,
        DsfBitOrder::LsbFirst,
        40_000,
    );
    let header = DsfFileHeader::build(fmt, 128)?;
    assert_eq!(header.blocks_per_channel()?, 2);
    assert_eq!(header.interleaved_frame_bytes()?, 8192);
    assert_eq!(header.data.audio_data_bytes()?, 16_384);
    assert_eq!(header.dsd.metadata_offset, 92 + 16_384);
    assert_eq!(header.dsd.total_file_size, 92 + 16_384 + 128);
    assert_eq!(header.trailing_padding_bits_per_channel()?, 65_536 - 40_000);

    let encoded = header.encode_le()?;
    assert_eq!(&encoded[0..4], b"DSD ");
    assert_eq!(&encoded[28..32], b"fmt ");
    assert_eq!(&encoded[80..84], b"data");

    let decoded = DsfFileHeader::decode_le(&encoded)?;
    assert_eq!(decoded, header);
    assert_eq!(
        decoded.metadata_region()?,
        Some(DsfMetadataRegion {
            offset: 92 + 16_384,
            byte_len: 128,
        })
    );
    assert!((decoded.duration_seconds() - (40_000.0 / 5_644_800.0)).abs() < 1e-12);
    Ok(())
}

#[test]
fn interleaved_4096_block_and_sample_addressing() -> Result<(), DsfSpecError> {
    let fmt = DsfFmtChunk::new(
        DsfChannelLayout::FivePointOne,
        DsdSampleRate::Dsd256,
        DsfBitOrder::MsbFirst,
        70_000,
    );
    let header = DsfFileHeader::build(fmt, 0)?;
    assert_eq!(header.blocks_per_channel()?, 3);
    assert_eq!(header.interleaved_frame_bytes()?, 6 * 4096);

    let loc_b0_c0 = header.block_location(0, 0)?;
    assert_eq!(loc_b0_c0.payload_offset, 0);
    assert_eq!(loc_b0_c0.file_offset, 92);
    assert_eq!(loc_b0_c0.byte_len, 4096);

    let loc_b1_c4 = header.block_location(1, 4)?;
    assert_eq!(loc_b1_c4.payload_offset, 6 * 4096 + 4 * 4096);
    assert_eq!(loc_b1_c4.file_offset, 92 + 10 * 4096);

    let sample_addr = header.sample_address(32_768 + 16 + 3, 2)?;
    assert_eq!(sample_addr.block_index, 1);
    assert_eq!(sample_addr.channel_index, 2);
    assert_eq!(sample_addr.byte_in_block, 2);
    assert_eq!(sample_addr.file_byte_offset, 92 + (6 + 2) * 4096 + 2);
    assert_eq!(sample_addr.physical_bit_shift, 4);

    assert_eq!(
        header.block_location(3, 0),
        Err(DsfSpecError::BlockIndexOutOfRange {
            block_index: 3,
            total_blocks: 3,
        })
    );
    assert_eq!(
        header.block_location(0, 6),
        Err(DsfSpecError::ChannelIndexOutOfRange {
            channel_index: 6,
            channel_count: 6,
        })
    );
    assert_eq!(
        header.sample_address(70_000, 0),
        Err(DsfSpecError::SampleIndexOutOfRange {
            sample_index: 70_000,
            sample_count: 70_000,
        })
    );
    Ok(())
}

#[test]
fn id3v2_metadata_offset_and_header_validation() -> Result<(), DsfSpecError> {
    let fmt = DsfFmtChunk::new(
        DsfChannelLayout::Stereo,
        DsdSampleRate::Dsd64,
        DsfBitOrder::LsbFirst,
        32_768,
    );
    let header_no_meta = DsfFileHeader::build(fmt, 0)?;
    assert_eq!(header_no_meta.metadata_region()?, None);
    assert_eq!(
        header_no_meta.validate_id3v2_header(b"ID3\x03\x00\x00\x00\x00\x00\x00"),
        Err(DsfSpecError::NoMetadataDeclared)
    );

    let header_with_meta = DsfFileHeader::build(fmt, 266)?;
    let valid_prefix = [b'I', b'D', b'3', 4, 0, 0, 0, 0, 2, 0];
    let info = header_with_meta.validate_id3v2_header(&valid_prefix)?;
    assert_eq!(info.version_major, 4);
    assert_eq!(info.version_minor, 0);
    assert_eq!(info.flags, 0);
    assert_eq!(info.payload_size, 256);
    assert_eq!(info.total_tag_size, 266);

    let oversized_prefix = [b'I', b'D', b'3', 3, 0, 0, 0, 0, 2, 1];
    assert_eq!(
        header_with_meta.validate_id3v2_header(&oversized_prefix),
        Err(DsfSpecError::Id3v2TagExceedsMetadataRegion {
            declared_tag_size: 267,
            available_bytes: 266,
        })
    );

    let bad_synchsafe = [b'I', b'D', b'3', 3, 0, 0, 0, 0x80, 0, 0];
    assert_eq!(
        parse_id3v2_header(&bad_synchsafe),
        Err(DsfSpecError::InvalidId3v2Header)
    );

    let mut invalid_overlap = header_with_meta;
    invalid_overlap.dsd.metadata_offset = 100;
    assert_eq!(
        invalid_overlap.validate(),
        Err(DsfSpecError::InvalidMetadataOffset {
            metadata_offset: 100,
            data_end_offset: 92 + 8192,
            total_file_size: 92 + 8192 + 266,
        })
    );
    Ok(())
}

#[test]
fn rejects_corrupted_chunks_and_mismatched_fields() -> Result<(), DsfSpecError> {
    let fmt = DsfFmtChunk::new(
        DsfChannelLayout::Stereo,
        DsdSampleRate::Dsd512,
        DsfBitOrder::LsbFirst,
        65_536,
    );
    let header = DsfFileHeader::build(fmt, 0)?;
    let valid_bytes = header.encode_le()?;

    let mut bad_magic = valid_bytes;
    bad_magic[0..4].copy_from_slice(b"RIFF");
    assert_eq!(
        DsfFileHeader::decode_le(&bad_magic),
        Err(DsfSpecError::InvalidChunkMagic {
            expected: *b"DSD ",
            actual: *b"RIFF",
        })
    );

    let mut bad_channel_count = valid_bytes;
    bad_channel_count[28 + 24..28 + 28].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(
        DsfFileHeader::decode_le(&bad_channel_count),
        Err(DsfSpecError::ChannelCountMismatch {
            channel_type: 2,
            expected: 2,
            actual: 4,
        })
    );

    let mut bad_reserved = valid_bytes;
    bad_reserved[28 + 48..28 + 52].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        DsfFileHeader::decode_le(&bad_reserved),
        Err(DsfSpecError::NonZeroReservedField { value: 1 })
    );

    let mut unaligned_data = valid_bytes;
    let bad_data_size = 12u64 + 8192 + 100;
    unaligned_data[84..92].copy_from_slice(&bad_data_size.to_le_bytes());
    unaligned_data[12..20].copy_from_slice(&(92 + 8192 + 100u64).to_le_bytes());
    assert_eq!(
        DsfFileHeader::decode_le(&unaligned_data),
        Err(DsfSpecError::UnalignedAudioDataSize {
            audio_data_bytes: 8292,
            frame_bytes: 8192,
        })
    );

    assert_eq!(
        DsfDsdChunk::decode_le(&valid_bytes[0..10]),
        Err(DsfSpecError::BufferTooShort {
            expected: 28,
            actual: 10,
        })
    );
    assert_eq!(
        DsfDataChunkHeader { chunk_size: 8 }.audio_data_bytes(),
        Err(DsfSpecError::DataChunkSizeTooSmall { actual: 8 })
    );

    let err_msg = format!("{}", DsfSpecError::InvalidBlockSize { actual: 2048 });
    assert!(err_msg.contains("4096"));
    assert!(err_msg.contains("2048"));
    Ok(())
}
