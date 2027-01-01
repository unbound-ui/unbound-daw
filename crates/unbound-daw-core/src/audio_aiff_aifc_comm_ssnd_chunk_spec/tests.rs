use std::collections::BTreeMap;

use super::{
    AifcCompression, AiffChunkError, AiffContainer, AiffFormType, CommChunk, FverChunk, MarkChunk,
    MarkerEntry, SsndChunk, aifc_version_1_timestamp, decode_extended80_f64, decode_pascal_string,
    decode_sample_rate_extended80, encode_extended80_f64, encode_pascal_string,
    encode_sample_rate_extended80, max_sample_rate_hz, min_sample_rate_hz, validate_sample_rate_hz,
};

fn assert_chinese_error(err: &AiffChunkError) {
    let msg = err.to_string();
    assert!(!msg.is_empty());
    assert!(
        msg.chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
    );
}

#[test]
fn extended80_standard_sample_rates_exact_bytes_and_roundtrip() -> Result<(), String> {
    let cases: [(f64, [u8; 10]); 5] = [
        (
            44_100.0,
            [0x40, 0x0E, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            48_000.0,
            [0x40, 0x0E, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            88_200.0,
            [0x40, 0x0F, 0xAC, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            96_000.0,
            [0x40, 0x0F, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
        (
            192_000.0,
            [0x40, 0x10, 0xBB, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        ),
    ];

    for (rate, expected) in cases {
        let encoded = encode_sample_rate_extended80(rate).map_err(|e| e.to_string())?;
        assert_eq!(encoded, expected);
        let decoded = decode_sample_rate_extended80(encoded).map_err(|e| e.to_string())?;
        assert_eq!(decoded, rate);
    }

    let fractional = 44_099.956_f64;
    let encoded_frac = encode_sample_rate_extended80(fractional).map_err(|e| e.to_string())?;
    let decoded_frac = decode_sample_rate_extended80(encoded_frac).map_err(|e| e.to_string())?;
    assert_eq!(decoded_frac.to_bits(), fractional.to_bits());
    Ok(())
}

#[test]
fn extended80_general_edge_cases_and_rejections() -> Result<(), String> {
    let zero_bytes = encode_extended80_f64(0.0).map_err(|e| e.to_string())?;
    assert_eq!(zero_bytes, [0u8; 10]);
    assert_eq!(
        decode_extended80_f64(zero_bytes).map_err(|e| e.to_string())?,
        0.0
    );

    let neg_val = -1234.5_f64;
    let neg_bytes = encode_extended80_f64(neg_val).map_err(|e| e.to_string())?;
    assert_eq!(
        decode_extended80_f64(neg_bytes).map_err(|e| e.to_string())?,
        neg_val
    );

    let tiny_subnormal = f64::from_bits(1);
    let sub_bytes = encode_extended80_f64(tiny_subnormal).map_err(|e| e.to_string())?;
    let sub_decoded = decode_extended80_f64(sub_bytes).map_err(|e| e.to_string())?;
    assert_eq!(sub_decoded.to_bits(), tiny_subnormal.to_bits());

    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        match encode_extended80_f64(invalid) {
            Ok(_) => return Err("应当拒绝非有限 f64 编码".to_string()),
            Err(err) => assert_chinese_error(&err),
        }
    }

    let raw_inf = [0x7F, 0xFF, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let raw_nan = [0x7F, 0xFF, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
    let raw_unnormal = [0x40, 0x0E, 0x2C, 0x44, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let raw_overflow = [0x7F, 0xFE, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    for bad in [raw_inf, raw_nan, raw_unnormal, raw_overflow] {
        match decode_extended80_f64(bad) {
            Ok(_) => return Err("应当拒绝非法 80-bit 扩展浮点编码".to_string()),
            Err(err) => assert_chinese_error(&err),
        }
    }

    for bad_rate in [
        0.0,
        -48_000.0,
        min_sample_rate_hz() - 0.1,
        max_sample_rate_hz() + 1.0,
        f64::NAN,
        f64::INFINITY,
    ] {
        match validate_sample_rate_hz(bad_rate) {
            Ok(()) => return Err("应当拒绝越界或非有限采样率".to_string()),
            Err(err) => assert_chinese_error(&err),
        }
    }
    Ok(())
}

#[test]
fn pascal_string_roundtrip_and_padding_validation() -> Result<(), String> {
    let even_text = encode_pascal_string("PCM!").map_err(|e| e.to_string())?;
    assert_eq!(even_text, vec![4, b'P', b'C', b'M', b'!', 0]);
    let (decoded_even, consumed_even) =
        decode_pascal_string(&even_text).map_err(|e| e.to_string())?;
    assert_eq!(decoded_even, "PCM!");
    assert_eq!(consumed_even, 6);

    let odd_text = encode_pascal_string("PCM").map_err(|e| e.to_string())?;
    assert_eq!(odd_text, vec![3, b'P', b'C', b'M']);
    let (decoded_odd, consumed_odd) = decode_pascal_string(&odd_text).map_err(|e| e.to_string())?;
    assert_eq!(decoded_odd, "PCM");
    assert_eq!(consumed_odd, 4);

    let bad_pad = vec![4, b'P', b'C', b'M', b'!', 0xFF];
    match decode_pascal_string(&bad_pad) {
        Ok(_) => return Err("应当拒绝非零填充字节的 Pascal 字符串".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let too_long = "a".repeat(256);
    match encode_pascal_string(&too_long) {
        Ok(_) => return Err("应当拒绝超长 Pascal 字符串".to_string()),
        Err(err) => assert_chinese_error(&err),
    }
    Ok(())
}

#[test]
fn aiff_roundtrip_with_odd_ssnd_padding_and_markers() -> Result<(), String> {
    let comm = CommChunk::new_aiff(1, 3, 8, 44_100.0);
    let ssnd = SsndChunk::new(0, 0, vec![0x10, 0x20, 0x30]);
    let mark = MarkChunk::new(vec![
        MarkerEntry {
            id: 1,
            position: 0,
            name: "Start".to_string(),
        },
        MarkerEntry {
            id: 2,
            position: 3,
            name: "End!".to_string(),
        },
    ]);
    let container = AiffContainer {
        form_type: AiffFormType::Aiff,
        fver: None,
        comm,
        ssnd: Some(ssnd),
        mark: Some(mark),
        unknown_chunk_sizes: BTreeMap::new(),
    };

    let bytes = container.encode().map_err(|e| e.to_string())?;
    assert_eq!(&bytes[0..4], b"FORM");
    assert_eq!(&bytes[8..12], b"AIFF");
    assert_eq!(bytes.last().copied(), Some(0x00));

    let decoded = AiffContainer::decode(&bytes).map_err(|e| e.to_string())?;
    assert_eq!(decoded, container);
    let marker_map = decoded.marker_by_id();
    assert_eq!(marker_map.len(), 2);
    assert_eq!(marker_map.get(&2).map(|m| m.name.as_str()), Some("End!"));

    let mut corrupted_pad = bytes;
    if let Some(last) = corrupted_pad.last_mut() {
        *last = 0x7F;
    }
    match AiffContainer::decode(&corrupted_pad) {
        Ok(_) => return Err("应当拒绝 SSND 奇数长度块的非零填充字节".to_string()),
        Err(err) => {
            assert_chinese_error(&err);
            assert!(matches!(err, AiffChunkError::InvalidPaddingByte { .. }));
        }
    }
    Ok(())
}

#[test]
fn aifc_all_supported_compressions_roundtrip() -> Result<(), String> {
    let configs = [
        (AifcCompression::None, 24u16, 48_000.0, 6usize),
        (AifcCompression::Sowt, 16u16, 88_200.0, 4usize),
        (AifcCompression::Fl32, 32u16, 96_000.0, 8usize),
        (AifcCompression::Fl64, 64u16, 192_000.0, 16usize),
    ];

    for (compression, bits, rate, frame_bytes) in configs {
        let comm = CommChunk::new_aifc(2, 2, bits, rate, compression, None);
        assert_eq!(
            comm.frame_byte_size().map_err(|e| e.to_string())?,
            frame_bytes
        );
        let ssnd = SsndChunk::new(4, 16, vec![0xAA; 4 + frame_bytes * 2]);
        let container = AiffContainer {
            form_type: AiffFormType::Aifc,
            fver: Some(FverChunk::version_1()),
            comm,
            ssnd: Some(ssnd),
            mark: None,
            unknown_chunk_sizes: BTreeMap::new(),
        };
        let encoded = container.encode().map_err(|e| e.to_string())?;
        let decoded = AiffContainer::decode(&encoded).map_err(|e| e.to_string())?;
        assert_eq!(decoded, container);
        assert_eq!(
            decoded.fver.map(|v| v.timestamp),
            Some(aifc_version_1_timestamp())
        );
    }
    Ok(())
}

#[test]
fn aifc_validation_rejects_bad_fver_compression_and_bit_depth() -> Result<(), String> {
    let bad_fver = FverChunk {
        timestamp: 0x0000_0001,
    };
    match bad_fver.encode_payload() {
        Ok(_) => return Err("应当拒绝非法 FVER 时间戳".to_string()),
        Err(err) => {
            assert_chinese_error(&err);
            assert!(matches!(err, AiffChunkError::InvalidFverTimestamp { .. }));
        }
    }

    match AifcCompression::from_fourcc(*b"alaw") {
        Ok(_) => return Err("应当拒绝不支持的压缩编码 FourCC".to_string()),
        Err(err) => {
            assert_chinese_error(&err);
            assert!(matches!(err, AiffChunkError::UnsupportedCompression { .. }));
        }
    }

    let bad_fl32 = CommChunk::new_aifc(2, 1, 16, 48_000.0, AifcCompression::Fl32, None);
    match bad_fl32.validate(AiffFormType::Aifc) {
        Ok(()) => return Err("应当拒绝位深非 32 的 fl32 COMM".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let bad_fl64 = CommChunk::new_aifc(2, 1, 32, 48_000.0, AifcCompression::Fl64, None);
    match bad_fl64.validate(AiffFormType::Aifc) {
        Ok(()) => return Err("应当拒绝位深非 64 的 fl64 COMM".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let missing_fver_container = AiffContainer {
        form_type: AiffFormType::Aifc,
        fver: None,
        comm: CommChunk::new_aifc(1, 0, 16, 48_000.0, AifcCompression::None, None),
        ssnd: None,
        mark: None,
        unknown_chunk_sizes: BTreeMap::new(),
    };
    match missing_fver_container.encode() {
        Ok(_) => return Err("应当拒绝缺少 FVER 块的 AIFC 容器".to_string()),
        Err(err) => {
            assert_chinese_error(&err);
            assert!(matches!(err, AiffChunkError::MissingRequiredChunk { .. }));
        }
    }
    Ok(())
}

#[test]
fn ssnd_and_mark_validation_rules() -> Result<(), String> {
    let comm = CommChunk::new_aiff(2, 4, 16, 48_000.0);

    let bad_offset_gt_block = SsndChunk::new(16, 16, vec![0u8; 64]);
    match bad_offset_gt_block.validate_against_comm(&comm) {
        Ok(()) => return Err("应当拒绝 offset >= block_size 的 SSND".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let short_ssnd = SsndChunk::new(2, 8, vec![0u8; 10]);
    match short_ssnd.validate_against_comm(&comm) {
        Ok(()) => return Err("应当拒绝音频字节数不足的 SSND".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let dup_mark = MarkChunk::new(vec![
        MarkerEntry {
            id: 7,
            position: 0,
            name: "A".to_string(),
        },
        MarkerEntry {
            id: 7,
            position: 2,
            name: "B".to_string(),
        },
    ]);
    match dup_mark.validate(Some(4)) {
        Ok(()) => return Err("应当拒绝重复 ID 的 MARK 块".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let non_positive_mark = MarkChunk::new(vec![MarkerEntry {
        id: 0,
        position: 1,
        name: "Zero".to_string(),
    }]);
    match non_positive_mark.validate(Some(4)) {
        Ok(()) => return Err("应当拒绝非正整数 ID 的 MARK 块".to_string()),
        Err(err) => assert_chinese_error(&err),
    }

    let out_of_range_mark = MarkChunk::new(vec![MarkerEntry {
        id: 1,
        position: 5,
        name: "PastEnd".to_string(),
    }]);
    match out_of_range_mark.validate(Some(4)) {
        Ok(()) => return Err("应当拒绝超出总帧数的 MARK 位置".to_string()),
        Err(err) => assert_chinese_error(&err),
    }
    Ok(())
}

#[test]
fn container_preserves_unknown_chunks_and_rejects_duplicates() -> Result<(), String> {
    let base = AiffContainer {
        form_type: AiffFormType::Aiff,
        fver: None,
        comm: CommChunk::new_aiff(1, 0, 16, 48_000.0),
        ssnd: None,
        mark: None,
        unknown_chunk_sizes: BTreeMap::new(),
    };
    let mut raw = base.encode().map_err(|e| e.to_string())?;
    raw.extend_from_slice(b"ANNO");
    raw.extend_from_slice(&3u32.to_be_bytes());
    raw.extend_from_slice(b"daw");
    raw.push(0);
    let new_form_size = (raw.len() - 8) as u32;
    raw[4..8].copy_from_slice(&new_form_size.to_be_bytes());

    let decoded = AiffContainer::decode(&raw).map_err(|e| e.to_string())?;
    assert_eq!(decoded.unknown_chunk_sizes.get(b"ANNO"), Some(&vec![3u32]));

    let mut dup_comm = base.encode().map_err(|e| e.to_string())?;
    let comm_payload = base
        .comm
        .encode_payload(AiffFormType::Aiff)
        .map_err(|e| e.to_string())?;
    dup_comm.extend_from_slice(b"COMM");
    dup_comm.extend_from_slice(&(comm_payload.len() as u32).to_be_bytes());
    dup_comm.extend_from_slice(&comm_payload);
    let dup_form_size = (dup_comm.len() - 8) as u32;
    dup_comm[4..8].copy_from_slice(&dup_form_size.to_be_bytes());

    match AiffContainer::decode(&dup_comm) {
        Ok(_) => return Err("应当拒绝重复 COMM 块".to_string()),
        Err(err) => {
            assert_chinese_error(&err);
            assert!(matches!(err, AiffChunkError::DuplicateChunk { .. }));
        }
    }
    Ok(())
}
