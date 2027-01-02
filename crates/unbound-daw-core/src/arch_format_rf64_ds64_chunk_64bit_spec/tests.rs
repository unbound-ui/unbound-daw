use super::{
    ChunkDescriptor, ChunkSizeEntry, ContainerHeader, Ds64Chunk, FourCc, JunkPlaceholderSpec,
    Rf64SpecError, UpgradeStrategy, ValidationPolicy, needs_rf64_upgrade, plan_junk_upgrade,
    resolve_chunk_size, validate_rf64_layout,
};

fn sample_ds64_over_4gb() -> Ds64Chunk {
    Ds64Chunk {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![ChunkSizeEntry {
            chunk_id: FourCc(*b"bext"),
            chunk_size: 602,
        }],
    }
}

#[test]
fn ds64_encode_decode_roundtrip() -> Result<(), Rf64SpecError> {
    let original = sample_ds64_over_4gb();
    let encoded = original.encode_payload()?;
    assert_eq!(encoded.len() as u64, 40);
    assert_eq!(original.total_chunk_len()?, 48);
    let decoded = Ds64Chunk::decode_payload(&encoded)?;
    assert_eq!(decoded, original);
    assert_eq!(
        decoded.lookup_override(FourCc(*b"data")),
        Some(5_000_000_000)
    );
    assert_eq!(decoded.lookup_override(FourCc(*b"bext")), Some(602));
    assert_eq!(decoded.lookup_override(FourCc(*b"cue ")), None);
    Ok(())
}

#[test]
fn ds64_rejects_short_and_mismatched_payload() {
    let short = [0u8; 20];
    assert_eq!(
        Ds64Chunk::decode_payload(&short),
        Err(Rf64SpecError::Ds64PayloadTooShort {
            actual: 20,
            minimum: 28,
        })
    );
    let mut bad_len = vec![0u8; 32];
    bad_len[24..28].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        Ds64Chunk::decode_payload(&bad_len),
        Err(Rf64SpecError::Ds64PayloadLengthMismatch {
            declared_entries: 1,
            expected: 40,
            actual: 32,
        })
    );
}

#[test]
fn ds64_rejects_reserved_and_duplicate_table_ids() {
    let reserved = Ds64Chunk {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![ChunkSizeEntry {
            chunk_id: FourCc(*b"data"),
            chunk_size: 128,
        }],
    };
    assert_eq!(
        reserved.to_table_map(),
        Err(Rf64SpecError::ReservedTableChunkId {
            chunk_id: FourCc(*b"data"),
        })
    );
    let duplicate = Ds64Chunk {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![
            ChunkSizeEntry {
                chunk_id: FourCc(*b"bext"),
                chunk_size: 602,
            },
            ChunkSizeEntry {
                chunk_id: FourCc(*b"bext"),
                chunk_size: 604,
            },
        ],
    };
    assert_eq!(
        duplicate.to_table_map(),
        Err(Rf64SpecError::DuplicateTableEntry {
            chunk_id: FourCc(*b"bext"),
        })
    );
}

#[test]
fn junk_upgrade_plans_cover_exact_trailing_and_keep_riff() -> Result<(), Rf64SpecError> {
    let policy = ValidationPolicy::default();
    let ds64_small = Ds64Chunk {
        riff_size: 4096,
        data_size: 4000,
        sample_count: 1000,
        table: Vec::new(),
    };
    assert!(!needs_rf64_upgrade(
        ds64_small.riff_size,
        ds64_small.data_size,
        &ds64_small.table
    ));
    let keep = plan_junk_upgrade(
        JunkPlaceholderSpec {
            chunk_offset: 12,
            payload_size: 28,
        },
        &ds64_small,
        &policy,
    )?;
    assert_eq!(keep.strategy, UpgradeStrategy::KeepRiff);
    assert_eq!(keep.target_container, FourCc(*b"RIFF"));
    assert_eq!(keep.target_header_size_32, 4096);

    let ds64_large = sample_ds64_over_4gb();
    let exact = plan_junk_upgrade(
        JunkPlaceholderSpec {
            chunk_offset: 12,
            payload_size: 40,
        },
        &ds64_large,
        &policy,
    )?;
    assert_eq!(exact.strategy, UpgradeStrategy::InPlaceExact);
    assert_eq!(exact.target_container, FourCc(*b"RF64"));
    assert_eq!(exact.target_header_size_32, u32::MAX);

    let trailing = plan_junk_upgrade(
        JunkPlaceholderSpec {
            chunk_offset: 12,
            payload_size: 64,
        },
        &ds64_large,
        &policy,
    )?;
    assert_eq!(
        trailing.strategy,
        UpgradeStrategy::InPlaceWithTrailingJunk {
            trailing_payload_size: 16,
        }
    );
    Ok(())
}

#[test]
fn junk_upgrade_rejects_bad_offset_capacity_and_remainder() {
    let ds64 = sample_ds64_over_4gb();
    let policy = ValidationPolicy::default();
    assert_eq!(
        plan_junk_upgrade(
            JunkPlaceholderSpec {
                chunk_offset: 20,
                payload_size: 40,
            },
            &ds64,
            &policy
        ),
        Err(Rf64SpecError::MisplacedJunkPlaceholder {
            offset: 20,
            expected: 12,
        })
    );
    assert_eq!(
        plan_junk_upgrade(
            JunkPlaceholderSpec {
                chunk_offset: 12,
                payload_size: 28,
            },
            &ds64,
            &policy
        ),
        Err(Rf64SpecError::JunkPlaceholderTooSmall {
            available: 28,
            required: 40,
        })
    );
    assert_eq!(
        plan_junk_upgrade(
            JunkPlaceholderSpec {
                chunk_offset: 12,
                payload_size: 44,
            },
            &ds64,
            &policy
        ),
        Err(Rf64SpecError::UnalignedJunkRemainder { remainder: 4 })
    );
    let strict_policy = ValidationPolicy {
        allow_trailing_junk_on_upgrade: false,
        ..ValidationPolicy::default()
    };
    assert_eq!(
        plan_junk_upgrade(
            JunkPlaceholderSpec {
                chunk_offset: 12,
                payload_size: 64,
            },
            &ds64,
            &strict_policy
        ),
        Err(Rf64SpecError::TrailingJunkNotAllowed {
            trailing_payload_size: 16,
        })
    );
}

#[test]
fn resolve_chunk_and_validate_full_layout() -> Result<(), Rf64SpecError> {
    let ds64 = Ds64Chunk {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![ChunkSizeEntry {
            chunk_id: FourCc(*b"cue "),
            chunk_size: 4_300_000_001,
        }],
    };
    let table_map = ds64.to_table_map()?;
    let header = ContainerHeader {
        container_id: FourCc(*b"RF64"),
        size_32: u32::MAX,
        form_type: FourCc(*b"WAVE"),
    };
    let chunks = vec![
        ChunkDescriptor {
            chunk_id: FourCc(*b"ds64"),
            offset: 12,
            size_32: 40,
        },
        ChunkDescriptor {
            chunk_id: FourCc(*b"fmt "),
            offset: 60,
            size_32: 16,
        },
        ChunkDescriptor {
            chunk_id: FourCc(*b"cue "),
            offset: 84,
            size_32: u32::MAX,
        },
        ChunkDescriptor {
            chunk_id: FourCc(*b"data"),
            offset: 100,
            size_32: u32::MAX,
        },
    ];
    let report = validate_rf64_layout(
        &header,
        &ds64,
        &chunks,
        Some(4),
        &ValidationPolicy::default(),
    )?;
    assert_eq!(report.file_size, 5_000_000_128);
    assert_eq!(report.total_frames, Some(1_250_000_000));
    assert!(report.upgrade_needed);
    assert_eq!(report.resolved_chunks[2].effective_size, 4_300_000_001);
    assert!(report.resolved_chunks[2].overridden_by_ds64);
    assert!(report.resolved_chunks[2].pad_byte_required);
    assert_eq!(report.resolved_chunks[3].effective_size, 5_000_000_000);

    let missing = ChunkDescriptor {
        chunk_id: FourCc(*b"LIST"),
        offset: 200,
        size_32: u32::MAX,
    };
    assert_eq!(
        resolve_chunk_size(&missing, &ds64, &table_map),
        Err(Rf64SpecError::MissingDs64Override {
            chunk_id: FourCc(*b"LIST"),
        })
    );
    Ok(())
}

#[test]
fn layout_validation_catches_header_alignment_and_sample_errors() {
    let ds64 = sample_ds64_over_4gb();
    let policy = ValidationPolicy::default();
    let bad_sentinel = ContainerHeader {
        container_id: FourCc(*b"RF64"),
        size_32: 1234,
        form_type: FourCc(*b"WAVE"),
    };
    let chunks = vec![ChunkDescriptor {
        chunk_id: FourCc(*b"ds64"),
        offset: 12,
        size_32: 40,
    }];
    assert_eq!(
        validate_rf64_layout(&bad_sentinel, &ds64, &chunks, Some(4), &policy),
        Err(Rf64SpecError::InvalidHeaderSentinel {
            actual_size_32: 1234,
        })
    );

    let valid_header = ContainerHeader {
        container_id: FourCc(*b"RF64"),
        size_32: u32::MAX,
        form_type: FourCc(*b"WAVE"),
    };
    let bad_first = vec![ChunkDescriptor {
        chunk_id: FourCc(*b"fmt "),
        offset: 12,
        size_32: 16,
    }];
    assert_eq!(
        validate_rf64_layout(&valid_header, &ds64, &bad_first, Some(4), &policy),
        Err(Rf64SpecError::UnexpectedFirstChunk {
            chunk_id: FourCc(*b"fmt "),
        })
    );
    assert_eq!(
        validate_rf64_layout(&valid_header, &ds64, &chunks, Some(0), &policy),
        Err(Rf64SpecError::ZeroBlockAlign)
    );
    assert_eq!(
        validate_rf64_layout(&valid_header, &ds64, &chunks, Some(6), &policy),
        Err(Rf64SpecError::UnalignedDataSize {
            data_size: 5_000_000_000,
            block_align: 6,
        })
    );
    let mut bad_samples = ds64.clone();
    bad_samples.sample_count = 42;
    assert_eq!(
        validate_rf64_layout(&valid_header, &bad_samples, &chunks, Some(4), &policy),
        Err(Rf64SpecError::SampleCountMismatch {
            declared: 42,
            expected: 1_250_000_000,
        })
    );
}
