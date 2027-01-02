use super::*;

fn build_dsf_header(
    channel_type: u32,
    channel_count: u32,
    sample_rate_hz: u32,
    bits_per_sample: u32,
    sample_count: u64,
    block_size: u32,
    data_payload_bytes: u64,
    metadata_pointer: u64,
    reserved: u32,
) -> Vec<u8> {
    let data_chunk_size = 12 + data_payload_bytes;
    let total_file_size = 28 + 52 + data_chunk_size;
    let mut buf = Vec::with_capacity(92);

    buf.extend_from_slice(b"DSD ");
    buf.extend_from_slice(&28u64.to_le_bytes());
    buf.extend_from_slice(&total_file_size.to_le_bytes());
    buf.extend_from_slice(&metadata_pointer.to_le_bytes());

    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&52u64.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&channel_type.to_le_bytes());
    buf.extend_from_slice(&channel_count.to_le_bytes());
    buf.extend_from_slice(&sample_rate_hz.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(&sample_count.to_le_bytes());
    buf.extend_from_slice(&block_size.to_le_bytes());
    buf.extend_from_slice(&reserved.to_le_bytes());

    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_chunk_size.to_le_bytes());
    buf
}

fn push_dff_chunk(buf: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    buf.extend_from_slice(tag);
    buf.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    buf.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        buf.push(0);
    }
}

fn build_dff_header(
    sample_rate_hz: u32,
    channel_tags: &[[u8; 4]],
    compression_tag: &[u8; 4],
    data_payload_bytes: u64,
) -> Vec<u8> {
    let mut inner = Vec::new();
    inner.extend_from_slice(b"DSD ");

    push_dff_chunk(&mut inner, b"FVER", &0x0105_0000u32.to_be_bytes());

    let mut prop = Vec::new();
    prop.extend_from_slice(b"SND ");
    push_dff_chunk(&mut prop, b"FS  ", &sample_rate_hz.to_be_bytes());

    let mut chnl = Vec::new();
    chnl.extend_from_slice(&(channel_tags.len() as u16).to_be_bytes());
    for tag in channel_tags {
        chnl.extend_from_slice(tag);
    }
    push_dff_chunk(&mut prop, b"CHNL", &chnl);

    let mut cmpr = Vec::new();
    cmpr.extend_from_slice(compression_tag);
    push_dff_chunk(&mut prop, b"CMPR", &cmpr);

    push_dff_chunk(&mut inner, b"PROP", &prop);

    inner.extend_from_slice(compression_tag);
    inner.extend_from_slice(&data_payload_bytes.to_be_bytes());

    let mut out = Vec::with_capacity(12 + inner.len());
    out.extend_from_slice(b"FRM8");
    out.extend_from_slice(&(inner.len() as u64).to_be_bytes());
    out.extend_from_slice(&inner);
    out
}

#[test]
fn dsd_rate_tier_classification() {
    assert_eq!(
        DsdRateTier::from_sample_rate(2_822_400),
        Some((DsdRateTier::Dsd64, DsdBaseFamily::Family44k1))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(5_644_800),
        Some((DsdRateTier::Dsd128, DsdBaseFamily::Family44k1))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(11_289_600),
        Some((DsdRateTier::Dsd256, DsdBaseFamily::Family44k1))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(22_579_200),
        Some((DsdRateTier::Dsd512, DsdBaseFamily::Family44k1))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(45_158_400),
        Some((DsdRateTier::Dsd1024, DsdBaseFamily::Family44k1))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(3_072_000),
        Some((DsdRateTier::Dsd64, DsdBaseFamily::Family48k))
    );
    assert_eq!(DsdRateTier::from_sample_rate(48_000), None);
}

#[test]
fn parse_valid_dsf_stereo_dsd64() -> Result<(), DsdValidationError> {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 32_768, 4096, 8192, 0, 0);
    let parsed = parse_dsf_header(&raw)?;
    assert_eq!(parsed.channel_count, 2);
    assert_eq!(parsed.rate_tier, DsdRateTier::Dsd64);
    assert_eq!(parsed.base_family, DsdBaseFamily::Family44k1);
    assert_eq!(parsed.bit_order, DsdBitOrder::LsbFirst);
    assert_eq!(parsed.data_payload_bytes, 8192);
    assert_eq!(parsed.chunks.len(), 3);
    Ok(())
}

#[test]
fn reject_dsf_bad_channel_count() {
    let raw = build_dsf_header(7, 2, 2_822_400, 1, 32_768, 4096, 8192, 0, 0);
    let err = parse_dsf_header(&raw).err();
    assert_eq!(err.map(|e| e.kind), Some(DsdErrorKind::InvalidChannelCount));
}

#[test]
fn reject_dsf_bad_block_size() {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 32_768, 2048, 8192, 0, 0);
    let err = parse_dsf_header(&raw).err();
    assert_eq!(err.map(|e| e.kind), Some(DsdErrorKind::InvalidBlockSize));
}

#[test]
fn reject_dsf_nonzero_reserved() {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 32_768, 4096, 8192, 0, 1);
    let err = parse_dsf_header(&raw).err();
    assert_eq!(
        err.map(|e| e.kind),
        Some(DsdErrorKind::InvalidReservedField)
    );
}

#[test]
fn reject_dsf_unaligned_payload() {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 32_768, 4096, 4096, 0, 0);
    let err = parse_dsf_header(&raw).err();
    assert_eq!(
        err.map(|e| e.kind),
        Some(DsdErrorKind::InvalidInterleaveAlignment)
    );
}

#[test]
fn reject_dsf_metadata_pointer_inside_data() {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 32_768, 4096, 8192, 100, 0);
    let err = parse_dsf_header(&raw).err();
    assert_eq!(
        err.map(|e| e.kind),
        Some(DsdErrorKind::InvalidMetadataPointer)
    );
}

#[test]
fn parse_valid_dff_stereo_dsd128() -> Result<(), DsdValidationError> {
    let raw = build_dff_header(5_644_800, &[*b"SLFT", *b"SRGT"], b"DSD ", 1024);
    let parsed = parse_dff_header(&raw)?;
    assert_eq!(parsed.channel_count, 2);
    assert_eq!(parsed.rate_tier, DsdRateTier::Dsd128);
    assert_eq!(parsed.compression, DsdCompressionKind::UncompressedDsd);
    assert_eq!(parsed.data_payload_bytes, 1024);
    Ok(())
}

#[test]
fn reject_dff_duplicate_channel_role() {
    let raw = build_dff_header(2_822_400, &[*b"SLFT", *b"SLFT"], b"DSD ", 1024);
    let err = parse_dff_header(&raw).err();
    assert_eq!(
        err.map(|e| e.kind),
        Some(DsdErrorKind::DuplicateChannelRole)
    );
}

#[test]
fn reject_dff_unaligned_byte_interleave() {
    let raw = build_dff_header(2_822_400, &[*b"SLFT", *b"SRGT"], b"DSD ", 1023);
    let err = parse_dff_header(&raw).err();
    assert_eq!(
        err.map(|e| e.kind),
        Some(DsdErrorKind::InvalidInterleaveAlignment)
    );
}

#[test]
fn reject_dff_unknown_channel_tag() {
    let raw = build_dff_header(2_822_400, &[*b"XXXX", *b"SRGT"], b"DSD ", 1024);
    let err = parse_dff_header(&raw).err();
    assert_eq!(err.map(|e| e.kind), Some(DsdErrorKind::UnknownChannelTag));
}

#[test]
fn inspect_and_plan_dsf_padding_and_audit() -> Result<(), DsdValidationError> {
    let raw = build_dsf_header(2, 2, 2_822_400, 1, 800, 4096, 8192, 0, 0);
    let summary = inspect_dsd_header_bytes(&raw)?;
    let plan = calculate_dsd_interleave_plan(&summary, Some(800))?;
    assert_eq!(plan.active_bytes_per_channel, 100);
    assert_eq!(plan.padding_bytes_per_channel, 3996);
    assert_eq!(plan.block_count, 1);
    assert_eq!(plan.frame_block_bytes, 8192);
    assert_eq!(plan.stream_bitrate_bps, 5_644_800);

    let audit = build_chunk_audit_report(&summary);
    assert_eq!(audit.container, DsdContainerKind::Dsf);
    assert_eq!(audit.chunk_count, 3);
    assert!(audit.seen_tags.contains("fmt "));
    assert_eq!(audit.bytes_by_tag.get("fmt "), Some(&52));
    Ok(())
}

#[test]
fn inspect_and_plan_dff_dst_compressed() -> Result<(), DsdValidationError> {
    let raw = build_dff_header(2_822_400, &[*b"SLFT", *b"SRGT"], b"DST ", 555);
    let summary = inspect_dsd_header_bytes(&raw)?;
    assert_eq!(summary.container, DsdContainerKind::Dff);
    assert_eq!(summary.compression, DsdCompressionKind::DstCompressed);
    let plan = calculate_dsd_interleave_plan(&summary, Some(4440))?;
    assert_eq!(plan.padding_bytes_per_channel, 0);
    assert_eq!(plan.interleave_mode, DsdInterleaveMode::ByteInterleaved);
    Ok(())
}

#[test]
fn reject_unknown_container_magic() {
    let err = inspect_dsd_header_bytes(b"RIFF0000WAVE").err();
    assert_eq!(err.map(|e| e.kind), Some(DsdErrorKind::InvalidMagic));
}

#[test]
fn error_messages_are_chinese() {
    let raw = build_dsf_header(2, 2, 44_100, 1, 32_768, 4096, 8192, 0, 0);
    if let Err(err) = parse_dsf_header(&raw) {
        assert!(err.message.contains("采样率"));
        assert!(err.to_string().contains("偏移"));
    } else {
        assert!(false);
    }
}
