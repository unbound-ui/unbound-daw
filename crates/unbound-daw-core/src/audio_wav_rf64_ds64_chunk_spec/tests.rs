use super::{
    ChunkSize64, Ds64Chunk, PcmFormat, RiffSizes, SpecError, UpgradeDecision, WavContainerKind,
    WaveHeader, align_even_u64, align_even_usize, can_replace_junk_in_place, compute_riff_size_u64,
    data_chunk_id, ds64_fixed_payload_len, encode_junk_placeholder, fnv1a_64, is_even_aligned_u64,
    padding_byte_for_u64, replace_junk_with_ds64, sentinel_size_u32, should_use_ds64,
};

#[test]
fn ds64_roundtrip_without_table() {
    let ds64 = Ds64Chunk::new(5_000_000_000, 4_999_999_900, 833_333_316);
    assert_eq!(ds64.payload_size_u64(), Ok(28));
    assert_eq!(ds64.payload_size_u32(), Ok(28));
    assert_eq!(ds64.total_chunk_size_u64(), Ok(36));

    let payload = match ds64.encode_payload() {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    assert_eq!(payload.len(), ds64_fixed_payload_len());
    let decoded_payload = Ds64Chunk::decode_payload(&payload);
    assert_eq!(decoded_payload, Ok(ds64.clone()));

    let chunk = match ds64.encode_chunk() {
        Ok(bytes) => bytes,
        Err(_) => return,
    };
    assert_eq!(&chunk[0..4], b"ds64");
    assert_eq!(
        u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
        28
    );
    let decoded_chunk = Ds64Chunk::decode_chunk(&chunk);
    assert_eq!(decoded_chunk, Ok(ds64));
}

#[test]
fn ds64_roundtrip_with_custom_table_entries() {
    let entry_a = ChunkSize64::new(*b"LIST", 0x0000_0001_0000_1234);
    let entry_b = ChunkSize64::new(*b"axml", 0x0000_0002_ABCD_EF00);
    assert!(entry_a.is_ok());
    assert!(entry_b.is_ok());
    let e_a = match entry_a {
        Ok(v) => v,
        Err(_) => return,
    };
    let e_b = match entry_b {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut ds64 = match Ds64Chunk::with_table(
        0x0000_0003_5000_0000,
        0x0000_0001_2000_0000,
        123_456_789,
        vec![e_a, e_b],
    ) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ds64.payload_size_u64(), Ok(52));
    assert_eq!(ds64.find_entry(*b"LIST"), Some(e_a));
    assert_eq!(ds64.find_entry(*b"nope"), None);

    let updated = match ChunkSize64::new(*b"LIST", 0x0000_0001_FFFF_0000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ds64.upsert_entry(updated), Ok(()));
    assert_eq!(ds64.find_entry(*b"LIST"), Some(updated));

    let entry_c = match ChunkSize64::new(*b"chna", 4096) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ds64.upsert_entry(entry_c), Ok(()));
    assert_eq!(ds64.table_entries.len(), 3);

    let removed = ds64.remove_entry(*b"axml");
    assert_eq!(removed, Some(e_b));
    assert_eq!(ds64.table_entries.len(), 2);

    let chunk = match ds64.encode_chunk() {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(Ds64Chunk::decode_chunk(&chunk), Ok(ds64.clone()));
    assert_eq!(ds64.checksum_fnv1a64(), Ok(fnv1a_64(&chunk)));

    let zero_entry = ChunkSize64 {
        chunk_id: [0, 0, 0, 0],
        chunk_size: 12,
    };
    assert_eq!(
        ds64.upsert_entry(zero_entry),
        Err(SpecError::InvalidChunkId { got: [0, 0, 0, 0] })
    );
}

#[test]
fn upgrade_and_downgrade_boundary_at_4gib() {
    let exact_limit = u32::MAX as u64;
    let over_limit = exact_limit + 1;

    assert!(!should_use_ds64(exact_limit, exact_limit, &[]));
    assert!(should_use_ds64(over_limit, exact_limit, &[]));
    assert!(should_use_ds64(exact_limit, over_limit, &[]));

    let ds64_fit = Ds64Chunk::new(exact_limit, exact_limit - 36, 100);
    assert!(!ds64_fit.requires_64bit_container());
    assert!(ds64_fit.can_downgrade_to_riff());
    assert_eq!(
        ds64_fit.evaluate_upgrade(WavContainerKind::Rf64),
        Ok(UpgradeDecision {
            target_kind: WavContainerKind::Riff,
            header_riff_size_u32: u32::MAX,
            header_data_size_u32: u32::MAX - 36,
            requires_ds64: false,
            required_junk_payload_len: 28,
        })
    );
    assert_eq!(
        ds64_fit.downgrade_to_riff(),
        Ok(RiffSizes {
            riff_size: u32::MAX,
            data_size: u32::MAX - 36,
            sample_count: 100,
        })
    );

    let ds64_rf64 = Ds64Chunk::new(over_limit, exact_limit, 200);
    assert!(ds64_rf64.requires_64bit_container());
    assert!(!ds64_rf64.can_downgrade_to_riff());
    assert_eq!(
        ds64_rf64.evaluate_upgrade(WavContainerKind::Rf64),
        Ok(UpgradeDecision {
            target_kind: WavContainerKind::Rf64,
            header_riff_size_u32: sentinel_size_u32(),
            header_data_size_u32: u32::MAX,
            requires_ds64: true,
            required_junk_payload_len: 28,
        })
    );
    assert_eq!(
        ds64_rf64.evaluate_upgrade(WavContainerKind::Bw64),
        Ok(UpgradeDecision {
            target_kind: WavContainerKind::Bw64,
            header_riff_size_u32: sentinel_size_u32(),
            header_data_size_u32: u32::MAX,
            requires_ds64: true,
            required_junk_payload_len: 28,
        })
    );
    assert_eq!(
        ds64_rf64.evaluate_upgrade(WavContainerKind::Riff),
        Ok(UpgradeDecision {
            target_kind: WavContainerKind::Rf64,
            header_riff_size_u32: sentinel_size_u32(),
            header_data_size_u32: u32::MAX,
            requires_ds64: true,
            required_junk_payload_len: 28,
        })
    );
    assert_eq!(
        ds64_rf64.downgrade_to_riff(),
        Err(SpecError::CannotDowngradeToRiff)
    );

    let ds64_data_over = Ds64Chunk::new(over_limit + 100, over_limit, 300);
    assert_eq!(
        ds64_data_over.evaluate_upgrade(WavContainerKind::Bw64),
        Ok(UpgradeDecision {
            target_kind: WavContainerKind::Bw64,
            header_riff_size_u32: sentinel_size_u32(),
            header_data_size_u32: sentinel_size_u32(),
            requires_ds64: true,
            required_junk_payload_len: 28,
        })
    );

    let entry = match ChunkSize64::new(*b"bext", 128) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(should_use_ds64(1024, 512, &[entry]));
    assert_eq!(data_chunk_id(), *b"data");
}

#[test]
fn wave_header_and_junk_placeholder_upgrade() {
    let hdr = WaveHeader {
        kind: WavContainerKind::Bw64,
        size_field: sentinel_size_u32(),
    };
    let encoded = hdr.encode();
    assert_eq!(&encoded[0..4], b"BW64");
    assert_eq!(&encoded[8..12], b"WAVE");
    assert_eq!(WaveHeader::decode(&encoded), Ok(hdr));
    assert!(WavContainerKind::Bw64.uses_ds64());
    assert!(WavContainerKind::Rf64.uses_ds64());
    assert!(!WavContainerKind::Riff.uses_ds64());
    assert_eq!(
        WavContainerKind::from_chunk_id(*b"RIFF"),
        Ok(WavContainerKind::Riff)
    );
    assert_eq!(
        WavContainerKind::from_chunk_id(*b"RF64"),
        Ok(WavContainerKind::Rf64)
    );

    assert_eq!(
        WaveHeader::decode(&[0u8; 4]),
        Err(SpecError::BufferTooShort {
            needed: 12,
            actual: 4,
        })
    );
    let mut bad_form = encoded;
    bad_form[8..12].copy_from_slice(b"AVI ");
    assert_eq!(
        WaveHeader::decode(&bad_form),
        Err(SpecError::InvalidWaveForm { got: *b"AVI " })
    );

    let mut junk_small = match encode_junk_placeholder(27) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(junk_small.len(), 36);
    assert_eq!(&junk_small[0..4], b"JUNK");

    let entry = match ChunkSize64::new(*b"chna", 4096) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ds64_big = match Ds64Chunk::with_table(5_000_000_000, 4_900_000_000, 1000, vec![entry]) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(can_replace_junk_in_place(&junk_small, &ds64_big), Ok(false));
    assert_eq!(
        replace_junk_with_ds64(&mut junk_small, &ds64_big),
        Err(SpecError::JunkTooSmall {
            available: 28,
            required: 40,
        })
    );

    let mut junk_large = match encode_junk_placeholder(52) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(can_replace_junk_in_place(&junk_large, &ds64_big), Ok(true));
    assert_eq!(replace_junk_with_ds64(&mut junk_large, &ds64_big), Ok(()));
    assert_eq!(
        Ds64Chunk::decode_chunk(&junk_large[0..48]),
        Ok(ds64_big.clone())
    );
    assert!(junk_large[48..].iter().all(|b| *b == 0));

    let mut short_buf = [0u8; 4];
    assert_eq!(
        replace_junk_with_ds64(&mut short_buf, &ds64_big),
        Err(SpecError::BufferTooShort {
            needed: 8,
            actual: 4,
        })
    );
    assert_eq!(
        can_replace_junk_in_place(&[0u8; 4], &ds64_big),
        Err(SpecError::BufferTooShort {
            needed: 8,
            actual: 4,
        })
    );
    let not_junk = *b"FMT \x1C\x00\x00\x00";
    assert_eq!(
        can_replace_junk_in_place(&not_junk, &ds64_big),
        Err(SpecError::InvalidChunkId { got: *b"FMT " })
    );
    let trunc_junk = *b"JUNK\x1C\x00\x00\x00\x00\x00";
    assert_eq!(
        can_replace_junk_in_place(&trunc_junk, &ds64_big),
        Err(SpecError::BufferTooShort {
            needed: 36,
            actual: 10,
        })
    );
}

#[test]
fn pcm_format_checked_math_alignment_and_fnv1a() {
    assert_eq!(
        PcmFormat::new(0, 24, 48_000),
        Err(SpecError::InvalidChannelCount { channels: 0 })
    );
    assert_eq!(
        PcmFormat::new(2, 24, 0),
        Err(SpecError::InvalidSampleRate { sample_rate: 0 })
    );
    assert_eq!(
        PcmFormat::new(2, 12, 48_000),
        Err(SpecError::InvalidBitDepth {
            bits_per_sample: 12,
        })
    );

    let fmt = match PcmFormat::new(2, 24, 48_000) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(fmt.bytes_per_sample(), 3);
    assert_eq!(fmt.block_align(), Ok(6));
    assert_eq!(fmt.byte_rate(), Ok(288_000));
    assert_eq!(fmt.frames_to_bytes(48_000), Ok(288_000));
    assert_eq!(fmt.bytes_to_frames_exact(288_000), Ok(48_000));
    assert_eq!(
        fmt.bytes_to_frames_exact(288_005),
        Err(SpecError::UnalignedDataLength {
            byte_len: 288_005,
            block_align: 6,
        })
    );
    assert_eq!(fmt.bytes_to_frames_floor(288_005), Ok(48_000));
    assert_eq!(fmt.frames_to_duration_ms(48_000), Ok(1000));
    assert_eq!(fmt.duration_ms_to_frames(1500), Ok(72_000));
    assert_eq!(
        fmt.frames_to_bytes(u64::MAX),
        Err(SpecError::ArithmeticOverflow)
    );

    assert_eq!(align_even_u64(0), Ok(0));
    assert_eq!(align_even_u64(5), Ok(6));
    assert_eq!(align_even_u64(u64::MAX), Err(SpecError::ArithmeticOverflow));
    assert_eq!(align_even_usize(7), Ok(8));
    assert_eq!(align_even_usize(8), Ok(8));
    assert!(is_even_aligned_u64(10));
    assert!(!is_even_aligned_u64(11));
    assert_eq!(padding_byte_for_u64(10), 0);
    assert_eq!(padding_byte_for_u64(11), 1);

    assert_eq!(compute_riff_size_u64(101, 29), Ok(4 + 8 + 102 + 30));
    assert_eq!(
        compute_riff_size_u64(u64::MAX, 0),
        Err(SpecError::ArithmeticOverflow)
    );

    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn decode_errors_and_chinese_display() {
    assert_eq!(
        ChunkSize64::new([0, 0, 0, 0], 10),
        Err(SpecError::InvalidChunkId { got: [0, 0, 0, 0] })
    );
    assert_eq!(
        ChunkSize64::decode_bytes(&[1u8; 4]),
        Err(SpecError::BufferTooShort {
            needed: 12,
            actual: 4,
        })
    );
    assert_eq!(
        Ds64Chunk::decode_payload(&[0u8; 27]),
        Err(SpecError::InvalidPayloadSize { size: 27 })
    );

    let mut unaligned = vec![0u8; 29];
    unaligned[24..28].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        Ds64Chunk::decode_payload(&unaligned),
        Err(SpecError::InvalidTableAlignment { remainder: 1 })
    );

    let mut mismatch = vec![0u8; 28];
    mismatch[24..28].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        Ds64Chunk::decode_payload(&mismatch),
        Err(SpecError::TableLengthMismatch {
            declared: 2,
            actual: 0,
        })
    );

    assert_eq!(
        Ds64Chunk::decode_chunk(&[0u8; 7]),
        Err(SpecError::BufferTooShort {
            needed: 8,
            actual: 7,
        })
    );
    assert_eq!(
        Ds64Chunk::decode_chunk(b"fmt \x1C\x00\x00\x00"),
        Err(SpecError::InvalidChunkId { got: *b"fmt " })
    );
    assert_eq!(
        Ds64Chunk::decode_chunk(b"ds64\x10\x00\x00\x00"),
        Err(SpecError::InvalidPayloadSize { size: 16 })
    );
    assert_eq!(
        Ds64Chunk::decode_chunk(b"ds64\x1C\x00\x00\x00\x00\x00"),
        Err(SpecError::BufferTooShort {
            needed: 36,
            actual: 10,
        })
    );
    let mut with_extra = vec![0u8; 38];
    with_extra[0..4].copy_from_slice(b"ds64");
    with_extra[4..8].copy_from_slice(&28u32.to_le_bytes());
    assert_eq!(
        Ds64Chunk::decode_chunk(&with_extra),
        Err(SpecError::TrailingBytes { extra: 2 })
    );

    let samples = [
        SpecError::BufferTooShort {
            needed: 10,
            actual: 4,
        },
        SpecError::InvalidChunkId { got: *b"XXXX" },
        SpecError::InvalidWaveForm { got: *b"YYYY" },
        SpecError::InvalidPayloadSize { size: 12 },
        SpecError::InvalidTableAlignment { remainder: 5 },
        SpecError::TableLengthMismatch {
            declared: 2,
            actual: 1,
        },
        SpecError::TrailingBytes { extra: 3 },
        SpecError::PayloadExceedsU32 {
            size: u32::MAX as u64 + 1,
        },
        SpecError::JunkTooSmall {
            available: 28,
            required: 40,
        },
        SpecError::ArithmeticOverflow,
        SpecError::InvalidChannelCount { channels: 0 },
        SpecError::InvalidSampleRate { sample_rate: 0 },
        SpecError::InvalidBitDepth {
            bits_per_sample: 13,
        },
        SpecError::UnalignedDataLength {
            byte_len: 5,
            block_align: 4,
        },
        SpecError::CannotDowngradeToRiff,
    ];
    for err in samples {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
