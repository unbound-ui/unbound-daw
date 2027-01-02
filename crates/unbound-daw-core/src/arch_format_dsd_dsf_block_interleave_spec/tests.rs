use super::*;

fn build_synthetic_dsf(
    channel_type: u32,
    channel_num: u32,
    sampling_frequency: u32,
    bits_per_sample: u32,
    sample_count: u64,
    block_size: u32,
    reserved: u32,
    blocks_per_channel: usize,
    id3_payload: Option<&[u8]>,
) -> Vec<u8> {
    let stride = channel_num as usize * block_size as usize;
    let payload_len = blocks_per_channel * stride;
    let data_chunk_size = 12u64 + payload_len as u64;
    let data_end = 80u64 + data_chunk_size;

    let (metadata_pointer, id3_bytes) = match id3_payload {
        Some(body) => {
            let mut tag = Vec::with_capacity(10 + body.len());
            tag.extend_from_slice(b"ID3");
            tag.push(3);
            tag.push(0);
            tag.push(0);
            let encoded = match encode_synchsafe_u32(body.len() as u32) {
                Ok(v) => v,
                Err(_) => [0, 0, 0, 0],
            };
            tag.extend_from_slice(&encoded);
            tag.extend_from_slice(body);
            (data_end, tag)
        }
        None => (0u64, Vec::new()),
    };

    let total_file_size = data_end + id3_bytes.len() as u64;
    let mut out = Vec::with_capacity(total_file_size as usize);

    out.extend_from_slice(b"DSD ");
    out.extend_from_slice(&28u64.to_le_bytes());
    out.extend_from_slice(&total_file_size.to_le_bytes());
    out.extend_from_slice(&metadata_pointer.to_le_bytes());

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&52u64.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&channel_type.to_le_bytes());
    out.extend_from_slice(&channel_num.to_le_bytes());
    out.extend_from_slice(&sampling_frequency.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(&sample_count.to_le_bytes());
    out.extend_from_slice(&block_size.to_le_bytes());
    out.extend_from_slice(&reserved.to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_chunk_size.to_le_bytes());
    for block_idx in 0..blocks_per_channel {
        for ch_idx in 0..channel_num {
            let fill = ((block_idx as u8).wrapping_mul(17)).wrapping_add(ch_idx as u8 + 1);
            out.extend(std::iter::repeat_n(fill, block_size as usize));
        }
    }
    out.extend_from_slice(&id3_bytes);
    out
}

#[test]
fn test_parse_valid_stereo_lsb_without_id3() {
    let bytes = build_synthetic_dsf(2, 2, 2_822_400, 1, 32_768, 4096, 0, 2, None);
    let spec = match parse_dsf_bytes(&bytes) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期解析成功，实际失败：{err}");
            return;
        }
    };
    assert_eq!(spec.channel_type, DsfChannelType::Stereo);
    assert_eq!(spec.sample_rate, DsfSampleRate::Dsd64);
    assert_eq!(spec.bit_order, DsfBitOrder::LsbFirst);
    assert_eq!(spec.data_info.num_blocks_per_channel, 2);
    assert_eq!(spec.data_info.stride_bytes, 8192);
    assert_eq!(spec.data_info.valid_sample_bytes_per_channel, 4096);
    assert_eq!(spec.data_info.trailing_padding_bytes_per_channel, 4096);
    assert!(spec.id3v2_header.is_none());
    assert_eq!(spec.channel_first_block_offsets.get(&0), Some(&92));
    assert_eq!(spec.channel_first_block_offsets.get(&1), Some(&4188));

    let summary = build_dsf_validation_summary(&spec);
    assert_eq!(summary.get("has_id3v2").map(String::as_str), Some("false"));
    assert_eq!(
        summary.get("block_size_per_channel").map(String::as_str),
        Some("4096")
    );
}

#[test]
fn test_parse_valid_stereo_msb_with_id3v2() {
    let id3_body = b"TIT2\x00\x00\x00\x04\x00\x00TEST";
    let bytes = build_synthetic_dsf(2, 2, 5_644_800, 8, 40_000, 4096, 0, 2, Some(id3_body));
    let spec = match parse_dsf_bytes(&bytes) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期包含 ID3v2 的文件解析成功，实际失败：{err}");
            return;
        }
    };
    assert_eq!(spec.bit_order, DsfBitOrder::MsbFirst);
    assert_eq!(spec.sample_rate, DsfSampleRate::Dsd128);
    let id3 = match spec.id3v2_header {
        Some(h) => h,
        None => {
            assert!(false, "预期存在 ID3v2 头部");
            return;
        }
    };
    assert_eq!(id3.major_version, 3);
    assert_eq!(id3.minor_version, 0);
    assert_eq!(id3.tag_body_size, id3_body.len() as u32);
    assert_eq!(id3.total_tag_size, (10 + id3_body.len()) as u64);
}

#[test]
fn test_reject_invalid_block_size() {
    let bytes = build_synthetic_dsf(2, 2, 2_822_400, 1, 8_192, 2048, 0, 1, None);
    let err = parse_dsf_bytes(&bytes);
    assert_eq!(err, Err(DsfSpecError::InvalidBlockSize { actual: 2048 }));
    if let Err(e) = err {
        assert!(e.message_zh().contains("4096"));
    }
}

#[test]
fn test_reject_invalid_bit_order_and_channel_mismatch() {
    let bad_bps = build_synthetic_dsf(2, 2, 2_822_400, 4, 8_192, 4096, 0, 1, None);
    assert_eq!(
        parse_dsf_bytes(&bad_bps),
        Err(DsfSpecError::InvalidBitsPerSample { value: 4 })
    );

    let bad_ch = build_synthetic_dsf(2, 1, 2_822_400, 1, 8_192, 4096, 0, 1, None);
    assert_eq!(
        parse_dsf_bytes(&bad_ch),
        Err(DsfSpecError::ChannelCountMismatch {
            channel_type: 2,
            expected: 2,
            actual: 1,
        })
    );
}

#[test]
fn test_reject_bad_metadata_pointer_cases() {
    let mut overlap = build_synthetic_dsf(2, 2, 2_822_400, 1, 8_192, 4096, 0, 1, Some(b"ABCD"));
    let bad_ptr = 100u64;
    overlap[20..28].copy_from_slice(&bad_ptr.to_le_bytes());
    assert_eq!(
        parse_dsf_bytes(&overlap),
        Err(DsfSpecError::MetadataPointerOverlapsData {
            pointer: 100,
            data_end: 8284,
        })
    );

    let mut oob = build_synthetic_dsf(2, 2, 2_822_400, 1, 8_192, 4096, 0, 1, None);
    let len = oob.len() as u64;
    oob[20..28].copy_from_slice(&len.to_le_bytes());
    assert_eq!(
        parse_dsf_bytes(&oob),
        Err(DsfSpecError::MetadataPointerOutOfBounds {
            pointer: len,
            total_file_size: len,
        })
    );

    let mut trailing = build_synthetic_dsf(2, 2, 2_822_400, 1, 8_192, 4096, 0, 1, None);
    trailing.extend_from_slice(b"EXTRA");
    let new_len = trailing.len() as u64;
    trailing[12..20].copy_from_slice(&new_len.to_le_bytes());
    assert_eq!(
        parse_dsf_bytes(&trailing),
        Err(DsfSpecError::TrailingBytesWithoutPointer {
            data_end: 8284,
            total_file_size: new_len,
        })
    );
}

#[test]
fn test_bit_order_conversion_roundtrip() {
    let mut lsb_block = vec![0u8; 4096];
    lsb_block[0] = 0b0001_1011;
    lsb_block[4095] = 0b1010_0000;

    let msb = match normalize_block_to_msb(&lsb_block, DsfBitOrder::LsbFirst) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "转换 MSB 失败：{err}");
            return;
        }
    };
    assert_eq!(msb[0], 0b1101_1000);
    assert_eq!(msb[4095], 0b0000_0101);

    let back = match normalize_block_to_lsb(&msb, DsfBitOrder::MsbFirst) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "转回 LSB 失败：{err}");
            return;
        }
    };
    assert_eq!(back, lsb_block);
    assert_eq!(reverse_bit_order_byte(0b1100_0010), 0b0100_0011);

    assert_eq!(
        normalize_block_to_msb(&[0u8; 16], DsfBitOrder::LsbFirst),
        Err(DsfSpecError::BlockLengthMismatch {
            actual: 16,
            expected: 4096,
        })
    );
}

#[test]
fn test_extract_channel_block_and_slice_plan() {
    let bytes = build_synthetic_dsf(2, 2, 11_289_600, 1, 33_000, 4096, 0, 2, None);
    let spec = match parse_dsf_bytes(&bytes) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期解析成功：{err}");
            return;
        }
    };
    let blk1_ch1 = match extract_channel_block(&bytes, &spec, 1, 1) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "预期提取块成功：{err}");
            return;
        }
    };
    assert_eq!(blk1_ch1.len(), 4096);
    assert_eq!(blk1_ch1[0], 19);

    let plan0 = match plan_block_slice(&spec, 0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期块切片计划成功：{err}");
            return;
        }
    };
    assert_eq!(plan0.valid_bytes_per_channel, 4096);
    assert_eq!(plan0.padding_bytes_per_channel, 0);

    let plan1 = match plan_block_slice(&spec, 1) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "预期尾块切片计划成功：{err}");
            return;
        }
    };
    assert_eq!(plan1.valid_bytes_per_channel, 29);
    assert_eq!(plan1.padding_bytes_per_channel, 4067);
}

#[test]
fn test_synchsafe_and_sample_rate_catalog() {
    let encoded = match encode_synchsafe_u32(0x1234_56) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期编码同步安全整数成功：{err}");
            return;
        }
    };
    let decoded = match decode_synchsafe_u32(encoded) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期解码同步安全整数成功：{err}");
            return;
        }
    };
    assert_eq!(decoded, 0x1234_56);
    assert_eq!(
        decode_synchsafe_u32([0x80, 0x00, 0x00, 0x00]),
        Err(DsfSpecError::InvalidSynchsafeByte {
            index: 0,
            value: 0x80,
        })
    );
    assert_eq!(
        encode_synchsafe_u32(0x1000_0000),
        Err(DsfSpecError::SynchsafeValueOutOfRange { value: 0x1000_0000 })
    );

    let rates = collect_supported_sample_rates();
    assert_eq!(rates.len(), 5);
    assert!(rates.contains(&2_822_400));
    assert!(rates.contains(&45_158_400));
    assert_eq!(canonical_block_size_bytes(), 4096);
}
