use super::*;

fn sample_stereo_24bit_48k() -> AudioFormatSpec {
    AudioFormatSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 24,
        block_align: 6,
        byte_rate: 288_000,
    }
}

fn build_header_bytes(id: [u8; 4], size: u32, wave: [u8; 4]) -> [u8; 12] {
    let mut buf = [0_u8; 12];
    buf[0..4].copy_from_slice(&id);
    buf[4..8].copy_from_slice(&size.to_le_bytes());
    buf[8..12].copy_from_slice(&wave);
    buf
}

#[test]
fn container_header_parses_rf64_and_riff() {
    let rf64_raw = build_header_bytes(*b"RF64", rf64_sentinel_u32(), *b"WAVE");
    let header = parse_container_header(&rf64_raw).ok();
    assert_eq!(
        header,
        Some(ContainerHeader {
            form: ContainerForm::Rf64Wave,
            declared_size_u32: u32::MAX,
            wave_id: ChunkId(*b"WAVE"),
        })
    );

    let bad_raw = build_header_bytes(*b"AVI ", 128, *b"WAVE");
    let err = parse_container_header(&bad_raw).err();
    assert!(matches!(
        err,
        Some(Rf64SpecError::UnsupportedContainerId { .. })
    ));
    if let Some(e) = err {
        assert!(e.message_zh().contains("不支持的容器标识"));
    }
}

#[test]
fn ds64_encode_decode_roundtrip_with_table() {
    let cfg = Rf64ValidationConfig::default();
    let ds64 = Ds64Chunk {
        declared_ck_size_u32: 40,
        riff_size: 6_000_000_000,
        data_size: 5_000_000_004,
        sample_count: 833_333_334,
        table_length: 1,
        table: vec![ChunkSize64Entry {
            chunk_id: ChunkId(*b"bext"),
            chunk_size: 602,
        }],
    };
    let encoded = encode_ds64_chunk(&ds64, &cfg).ok();
    assert!(encoded.is_some());
    if let Some(bytes) = encoded {
        assert_eq!(bytes.len(), 48);
        let decoded = parse_ds64_chunk(&bytes, &cfg).ok();
        assert_eq!(decoded, Some(ds64));
    }
}

#[test]
fn ds64_rejects_table_overflow_and_duplicate_ids() {
    let cfg = Rf64ValidationConfig {
        max_table_entries: 4,
        ..Rf64ValidationConfig::default()
    };
    let dup = Ds64Chunk {
        declared_ck_size_u32: 52,
        riff_size: 1024,
        data_size: 600,
        sample_count: 100,
        table_length: 2,
        table: vec![
            ChunkSize64Entry {
                chunk_id: ChunkId(*b"bext"),
                chunk_size: 100,
            },
            ChunkSize64Entry {
                chunk_id: ChunkId(*b"bext"),
                chunk_size: 200,
            },
        ],
    };
    assert!(matches!(
        encode_ds64_chunk(&dup, &cfg),
        Err(Rf64SpecError::DuplicateDs64TableEntry { .. })
    ));

    let too_many = expected_ds64_body_len(u32::MAX);
    assert!(too_many.is_ok());

    let mut raw = vec![0_u8; 36];
    raw[0..4].copy_from_slice(b"ds64");
    raw[4..8].copy_from_slice(&28_u32.to_le_bytes());
    raw[32..36].copy_from_slice(&5_u32.to_le_bytes());
    assert!(matches!(
        parse_ds64_chunk(&raw, &cfg),
        Err(Rf64SpecError::Ds64TableTooLarge {
            table_length: 5,
            limit: 4
        })
    ));
}

#[test]
fn rejects_reserved_chunk_id_in_ds64_table() {
    let cfg = Rf64ValidationConfig::default();
    let bad = Ds64Chunk {
        declared_ck_size_u32: 40,
        riff_size: 1024,
        data_size: 600,
        sample_count: 100,
        table_length: 1,
        table: vec![ChunkSize64Entry {
            chunk_id: ChunkId(*b"data"),
            chunk_size: 600,
        }],
    };
    assert!(matches!(
        encode_ds64_chunk(&bad, &cfg),
        Err(Rf64SpecError::ReservedChunkIdInTable { .. })
    ));
}

#[test]
fn validates_large_rf64_with_sentinel_and_duration() {
    let cfg = Rf64ValidationConfig::default();
    let fmt = sample_stereo_24bit_48k();
    let sample_count = 800_000_000_u64;
    let data_size = sample_count * 6;
    let riff_size = 4 + (8 + 40) + (8 + 16) + (8 + 602) + (8 + data_size);
    let header = ContainerHeader {
        form: ContainerForm::Rf64Wave,
        declared_size_u32: u32::MAX,
        wave_id: ChunkId(*b"WAVE"),
    };
    let ds64 = Ds64Chunk {
        declared_ck_size_u32: 40,
        riff_size,
        data_size,
        sample_count,
        table_length: 1,
        table: vec![ChunkSize64Entry {
            chunk_id: ChunkId(*b"bext"),
            chunk_size: 602,
        }],
    };
    let chunks = vec![
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"ds64"),
            header_size_u32: 40,
            offset: 12,
        },
        ScannedChunkHeader {
            chunk_id: fmt_chunk_id(),
            header_size_u32: 16,
            offset: 60,
        },
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"bext"),
            header_size_u32: 602,
            offset: 84,
        },
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"data"),
            header_size_u32: u32::MAX,
            offset: 694,
        },
    ];
    let report = validate_rf64_spec(&header, &ds64, &chunks, Some(&fmt), &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.requires_rf64);
        assert!(!r.can_downgrade_to_riff);
        assert!(r.sentinel_chunks.contains(b"data"));
        assert_eq!(r.table_entry_count, 1);
        assert_eq!(r.duration_millis, Some(16_666_666));
        assert!(r.summary_zh.contains("需保留 64 位扩展格式"));
    }
}

#[test]
fn detects_sample_table_overflow_and_alignment_error() {
    let cfg = Rf64ValidationConfig::default();
    let fmt = sample_stereo_24bit_48k();
    let header = ContainerHeader {
        form: ContainerForm::Rf64Wave,
        declared_size_u32: u32::MAX,
        wave_id: ChunkId(*b"WAVE"),
    };
    let overflow_ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 1024,
        data_size: 600,
        sample_count: u64::MAX / 2,
        table_length: 0,
        table: Vec::new(),
    };
    assert!(matches!(
        validate_rf64_spec(&header, &overflow_ds64, &[], Some(&fmt), &cfg),
        Err(Rf64SpecError::SampleTableOverflow { .. })
    ));

    let misaligned_ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 1024,
        data_size: 601,
        sample_count: 100,
        table_length: 0,
        table: Vec::new(),
    };
    assert!(matches!(
        validate_rf64_spec(&header, &misaligned_ds64, &[], Some(&fmt), &cfg),
        Err(Rf64SpecError::DataSizeNotFrameAligned { remainder: 1, .. })
    ));

    let mismatch_ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 1024,
        data_size: 600,
        sample_count: 99,
        table_length: 0,
        table: Vec::new(),
    };
    assert!(matches!(
        validate_rf64_spec(&header, &mismatch_ds64, &[], Some(&fmt), &cfg),
        Err(Rf64SpecError::SampleCountDataSizeMismatch { .. })
    ));
}

#[test]
fn detects_missing_sentinel_unlisted_chunk_and_first_chunk_order() {
    let cfg = Rf64ValidationConfig::default();
    let header_no_sentinel = ContainerHeader {
        form: ContainerForm::Rf64Wave,
        declared_size_u32: 100,
        wave_id: ChunkId(*b"WAVE"),
    };
    let large_ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 5_000_000_000,
        data_size: 4_500_000_000,
        sample_count: 750_000_000,
        table_length: 0,
        table: Vec::new(),
    };
    assert!(matches!(
        validate_rf64_spec(&header_no_sentinel, &large_ds64, &[], None, &cfg),
        Err(Rf64SpecError::MissingSentinelOnLargeRiff { .. })
    ));

    let header_ok = ContainerHeader {
        form: ContainerForm::Rf64Wave,
        declared_size_u32: u32::MAX,
        wave_id: ChunkId(*b"WAVE"),
    };
    let small_ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 512,
        data_size: 120,
        sample_count: 20,
        table_length: 0,
        table: Vec::new(),
    };
    let wrong_order = vec![build_junk_placeholder_header()];
    assert!(matches!(
        validate_rf64_spec(&header_ok, &small_ds64, &wrong_order, None, &cfg),
        Err(Rf64SpecError::Ds64NotFirstChunk { .. })
    ));

    let unlisted_sentinel = vec![
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"ds64"),
            header_size_u32: 28,
            offset: 12,
        },
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"list"),
            header_size_u32: u32::MAX,
            offset: 48,
        },
    ];
    assert!(matches!(
        validate_rf64_spec(&header_ok, &small_ds64, &unlisted_sentinel, None, &cfg),
        Err(Rf64SpecError::MissingDs64TableEntry { .. })
    ));
}

#[test]
fn allows_safe_downgrade_report_for_small_rf64() {
    let cfg = Rf64ValidationConfig::default();
    let fmt = sample_stereo_24bit_48k();
    let header = ContainerHeader {
        form: ContainerForm::Rf64Wave,
        declared_size_u32: 4 + 36 + 24 + 128,
        wave_id: ChunkId(*b"WAVE"),
    };
    let ds64 = Ds64Chunk {
        declared_ck_size_u32: 28,
        riff_size: 192,
        data_size: 120,
        sample_count: 20,
        table_length: 0,
        table: Vec::new(),
    };
    let chunks = vec![
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"ds64"),
            header_size_u32: 28,
            offset: 12,
        },
        ScannedChunkHeader {
            chunk_id: fmt_chunk_id(),
            header_size_u32: 16,
            offset: 48,
        },
        ScannedChunkHeader {
            chunk_id: ChunkId(*b"data"),
            header_size_u32: 120,
            offset: 72,
        },
    ];
    let report = validate_rf64_spec(&header, &ds64, &chunks, Some(&fmt), &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(!r.requires_rf64);
        assert!(r.can_downgrade_to_riff);
        assert_eq!(r.minimum_riff_bytes, 168);
        assert!(r.summary_zh.contains("可安全回退为标准 RIFF/WAVE"));
    }
}
