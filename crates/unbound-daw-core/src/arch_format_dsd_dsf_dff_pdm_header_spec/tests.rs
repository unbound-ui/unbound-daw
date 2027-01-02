use super::{
    DsdBaseRateFamily, DsdBitOrder, DsdChannelLayout, DsdContainerFormat, DsdInterleaveMode,
    DsdRateTier, DsdValidationError, decode_syncsafe_u32, encode_syncsafe_u32, parse_dff_header,
    parse_dsd_header, parse_dsf_header, plan_channel_blocks, summarize_reports,
    validate_id3v2_tail,
};

fn build_id3v2_tag(major: u8, revision: u8, flags: u8, payload_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(10 + payload_len);
    out.extend_from_slice(b"ID3");
    out.push(major);
    out.push(revision);
    out.push(flags);
    let encoded = match encode_syncsafe_u32(payload_len as u32) {
        Ok(bytes) => bytes,
        Err(_) => [0, 0, 0, 0],
    };
    out.extend_from_slice(&encoded);
    out.resize(10 + payload_len, 0x20);
    if major == 4 && (flags & 0x10) != 0 {
        out.extend_from_slice(b"3DI");
        out.push(major);
        out.push(revision);
        out.push(flags);
        out.extend_from_slice(&encoded);
    }
    out
}

fn build_dsf(
    channel_type: u32,
    channel_count: u32,
    sample_rate_hz: u32,
    bits_per_sample: u32,
    sample_count_per_channel: u64,
    block_size: u32,
    frames: u64,
    id3_tag: Option<&[u8]>,
) -> Vec<u8> {
    let data_payload_size = frames
        .saturating_mul(u64::from(channel_count))
        .saturating_mul(u64::from(block_size));
    let metadata_offset = match id3_tag {
        Some(_) => 92u64.saturating_add(data_payload_size),
        None => 0u64,
    };
    let tail_len = id3_tag.map_or(0usize, <[u8]>::len);
    let total_file_size = 92u64
        .saturating_add(data_payload_size)
        .saturating_add(tail_len as u64);

    let mut out = Vec::with_capacity(total_file_size as usize);
    out.extend_from_slice(b"DSD ");
    out.extend_from_slice(&28u64.to_le_bytes());
    out.extend_from_slice(&total_file_size.to_le_bytes());
    out.extend_from_slice(&metadata_offset.to_le_bytes());

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&52u64.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&channel_type.to_le_bytes());
    out.extend_from_slice(&channel_count.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(&sample_count_per_channel.to_le_bytes());
    out.extend_from_slice(&block_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&(12u64.saturating_add(data_payload_size)).to_le_bytes());
    out.resize(92 + data_payload_size as usize, 0x55);
    if let Some(tag) = id3_tag {
        out.extend_from_slice(tag);
    }
    out
}

fn push_dff_chunk(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    out.extend_from_slice(payload);
}

fn build_dff(
    sample_rate_hz: u32,
    channel_count: u16,
    data_payload_len: usize,
    id3_tag: Option<&[u8]>,
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(b"DSD ");
    push_dff_chunk(&mut body, b"FVER", &0x0105_0000u32.to_be_bytes());

    let mut prop = Vec::new();
    prop.extend_from_slice(b"SND ");
    push_dff_chunk(&mut prop, b"FS  ", &sample_rate_hz.to_be_bytes());
    push_dff_chunk(&mut prop, b"CHNL", &channel_count.to_be_bytes());
    push_dff_chunk(&mut prop, b"CMPR", b"DSD ");
    push_dff_chunk(&mut body, b"PROP", &prop);

    let data = vec![0xAAu8; data_payload_len];
    push_dff_chunk(&mut body, b"DSD ", &data);
    if let Some(tag) = id3_tag {
        push_dff_chunk(&mut body, b"ID3 ", tag);
    }

    let mut out = Vec::with_capacity(12 + body.len());
    out.extend_from_slice(b"FRM8");
    out.extend_from_slice(&(body.len() as u64).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn rate_tiers_cover_dsd64_dsd128_dsd256() {
    assert_eq!(
        DsdRateTier::from_sample_rate(2_822_400),
        Some((DsdRateTier::Dsd64, DsdBaseRateFamily::Family44100))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(5_644_800),
        Some((DsdRateTier::Dsd128, DsdBaseRateFamily::Family44100))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(11_289_600),
        Some((DsdRateTier::Dsd256, DsdBaseRateFamily::Family44100))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(3_072_000),
        Some((DsdRateTier::Dsd64, DsdBaseRateFamily::Family48000))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(6_144_000),
        Some((DsdRateTier::Dsd128, DsdBaseRateFamily::Family48000))
    );
    assert_eq!(
        DsdRateTier::from_sample_rate(12_288_000),
        Some((DsdRateTier::Dsd256, DsdBaseRateFamily::Family48000))
    );
    assert_eq!(DsdRateTier::from_sample_rate(44_100), None);
    assert_eq!(
        DsdRateTier::Dsd256.rate_hz(DsdBaseRateFamily::Family44100),
        11_289_600
    );
}

#[test]
fn syncsafe_roundtrip_and_invalid_bit() {
    let encoded = encode_syncsafe_u32(0x12345);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        assert_eq!(decode_syncsafe_u32(bytes), Ok(0x12345));
    }
    assert_eq!(
        decode_syncsafe_u32([0x80, 0, 0, 0]),
        Err(DsdValidationError::InvalidId3v2SyncsafeSize)
    );
    assert_eq!(
        encode_syncsafe_u32(0x1000_0000),
        Err(DsdValidationError::InvalidId3v2SyncsafeSize)
    );
}

#[test]
fn parse_valid_dsf_with_id3v2_tail() {
    let tag = build_id3v2_tag(3, 0, 0, 32);
    let buf = build_dsf(2, 2, 5_644_800, 1, 16_384, 4096, 1, Some(&tag));
    let parsed = parse_dsf_header(&buf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.rate_tier, DsdRateTier::Dsd128);
        assert_eq!(spec.base_family, DsdBaseRateFamily::Family44100);
        assert_eq!(spec.channel_layout, DsdChannelLayout::Stereo);
        assert_eq!(spec.channel_count, 2);
        assert_eq!(spec.bit_order, DsdBitOrder::LsbFirst);
        assert_eq!(
            spec.interleave_mode,
            DsdInterleaveMode::BlockPerChannel {
                block_size_bytes: 4096
            }
        );
        assert_eq!(spec.data_payload_size, 8192);
        assert_eq!(spec.id3v2_tail.map(|t| t.total_size), Some(42));
    }
}

#[test]
fn parse_valid_dsf_with_id3v24_footer() {
    let tag = build_id3v2_tag(4, 0, 0x10, 16);
    let buf = build_dsf(1, 1, 2_822_400, 8, 8192, 4096, 1, Some(&tag));
    let parsed = parse_dsf_header(&buf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.bit_order, DsdBitOrder::MsbFirst);
        assert_eq!(spec.id3v2_tail.map(|t| t.major_version), Some(4));
        assert_eq!(spec.id3v2_tail.map(|t| t.total_size), Some(36));
    }
}

#[test]
fn reject_dsf_invalid_block_size_and_sample_overflow() {
    let bad_block = build_dsf(2, 2, 2_822_400, 1, 4096, 2048, 1, None);
    assert_eq!(
        parse_dsf_header(&bad_block),
        Err(DsdValidationError::InvalidBlockSize { block_size: 2048 })
    );

    let bad_samples = build_dsf(2, 2, 2_822_400, 1, 40_000, 4096, 1, None);
    assert_eq!(
        parse_dsf_header(&bad_samples),
        Err(DsdValidationError::SampleCountOutOfRange {
            declared_samples: 40_000,
            max_capacity_samples: 32_768,
        })
    );
}

#[test]
fn reject_dsf_channel_layout_mismatch() {
    let buf = build_dsf(2, 4, 2_822_400, 1, 4096, 4096, 1, None);
    assert_eq!(
        parse_dsf_header(&buf),
        Err(DsdValidationError::InvalidChannelLayout {
            channel_type: 2,
            channel_count: 4,
        })
    );
}

#[test]
fn reject_dsf_invalid_metadata_offset_and_tail_magic() {
    let mut bad_offset = build_dsf(2, 2, 2_822_400, 1, 4096, 4096, 1, None);
    bad_offset[20..28].copy_from_slice(&100u64.to_le_bytes());
    assert_eq!(
        parse_dsf_header(&bad_offset),
        Err(DsdValidationError::InvalidMetadataOffset {
            offset: 100,
            data_end: 8284,
            file_size: 8284,
        })
    );

    let mut bad_tag = build_id3v2_tag(3, 0, 0, 8);
    bad_tag[0] = b'X';
    let buf = build_dsf(2, 2, 2_822_400, 1, 4096, 4096, 1, Some(&bad_tag));
    assert_eq!(
        parse_dsf_header(&buf),
        Err(DsdValidationError::InvalidId3v2Header)
    );
}

#[test]
fn parse_valid_dff_with_and_without_id3() {
    let tag = build_id3v2_tag(3, 0, 0, 12);
    let buf = build_dff(11_289_600, 2, 64, Some(&tag));
    let parsed = parse_dff_header(&buf);
    assert!(parsed.is_ok());
    if let Ok(spec) = parsed {
        assert_eq!(spec.rate_tier, DsdRateTier::Dsd256);
        assert_eq!(spec.channel_count, 2);
        assert_eq!(spec.bit_order, DsdBitOrder::MsbFirst);
        assert_eq!(spec.interleave_mode, DsdInterleaveMode::ByteInterleaved);
        assert_eq!(spec.sample_count_per_channel, 256);
        assert_eq!(spec.id3v2_tail.map(|t| t.total_size), Some(22));
    }

    let plain = build_dff(2_822_400, 2, 16, None);
    assert!(parse_dff_header(&plain).is_ok());
}

#[test]
fn reject_dff_misaligned_and_missing_chunk() {
    let misaligned = build_dff(2_822_400, 2, 15, None);
    assert_eq!(
        parse_dff_header(&misaligned),
        Err(DsdValidationError::DataSizeMisaligned {
            data_bytes: 15,
            alignment: 2,
        })
    );

    let mut body = Vec::new();
    body.extend_from_slice(b"DSD ");
    push_dff_chunk(&mut body, b"FVER", &0x0105_0000u32.to_be_bytes());
    let mut missing = Vec::new();
    missing.extend_from_slice(b"FRM8");
    missing.extend_from_slice(&(body.len() as u64).to_be_bytes());
    missing.extend_from_slice(&body);
    assert_eq!(
        parse_dff_header(&missing),
        Err(DsdValidationError::MissingDffChunk { chunk: "FS  " })
    );
}

#[test]
fn validate_id3v2_tail_direct_checks() {
    let tag = build_id3v2_tag(3, 0, 0, 20);
    let info = validate_id3v2_tail(&tag, 0);
    assert!(info.is_ok());
    assert_eq!(info.map(|v| v.tag_payload_size), Ok(20));

    let bad_ver = build_id3v2_tag(5, 0, 0, 4);
    assert_eq!(
        validate_id3v2_tail(&bad_ver, 0),
        Err(DsdValidationError::InvalidId3v2Version {
            major: 5,
            revision: 0,
        })
    );
}

#[test]
fn plan_blocks_and_summarize_reports() {
    let plan = plan_channel_blocks(DsdContainerFormat::Dsf, 6, 4096 * 6 * 2, 4096);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.frame_count, 2);
        assert_eq!(p.bytes_per_channel, 8192);
        assert_eq!(p.samples_per_channel_capacity, 65_536);
    }

    let tag = build_id3v2_tag(3, 0, 0, 8);
    let r1 = parse_dsd_header(&build_dsf(2, 2, 2_822_400, 1, 4096, 4096, 1, Some(&tag)));
    let r2 = parse_dsd_header(&build_dff(5_644_800, 2, 32, None));
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(rep1), Ok(rep2)) = (r1, r2) {
        let summary = summarize_reports(&[rep1, rep2]);
        assert_eq!(summary.total_files, 2);
        assert_eq!(summary.files_with_id3v2, 1);
        assert_eq!(summary.tier_counts.get(&DsdRateTier::Dsd64), Some(&1));
        assert_eq!(summary.tier_counts.get(&DsdRateTier::Dsd128), Some(&1));
        assert!(summary.containers_seen.contains(&DsdContainerFormat::Dsf));
        assert!(summary.containers_seen.contains(&DsdContainerFormat::Dff));
    }
}

#[test]
fn error_messages_are_chinese() {
    let err = DsdValidationError::UnsupportedSampleRate { rate_hz: 44_100 };
    let msg = err.to_string();
    assert!(msg.contains("采样率"));
    assert!(msg.contains("44100"));
}
