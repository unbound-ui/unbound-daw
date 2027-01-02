use super::*;

#[test]
fn ds64_roundtrip_with_extra_table_entries() {
    let chunk = Ds64Chunk {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![
            ChunkSizeEntry::new(FourCc(*b"bext"), 4_300_000_000),
            ChunkSizeEntry::new(FourCc(*b"LIST"), 4_400_000_000),
        ],
    };
    let encoded = chunk.encode_chunk_le().ok();
    assert!(encoded.is_some());
    let bytes = encoded.unwrap_or_default();
    assert_eq!(bytes.len(), 8 + 28 + 24);
    let decoded = Ds64Chunk::decode_chunk_le(&bytes);
    assert_eq!(decoded, Ok(chunk));
}

#[test]
fn ds64_rejects_duplicate_and_reserved_entries() {
    let dup = Ds64Chunk {
        riff_size: 100,
        data_size: 40,
        sample_count: 10,
        table: vec![
            ChunkSizeEntry::new(FourCc(*b"bext"), 16),
            ChunkSizeEntry::new(FourCc(*b"bext"), 32),
        ],
    };
    assert!(matches!(
        dup.encode_payload_le(),
        Err(Rf64SpecError::Ds64DuplicateTableEntry { .. })
    ));

    let reserved = Ds64Chunk {
        riff_size: 100,
        data_size: 40,
        sample_count: 10,
        table: vec![ChunkSizeEntry::new(FourCc(*b"data"), 40)],
    };
    assert!(matches!(
        reserved.encode_payload_le(),
        Err(Rf64SpecError::Ds64ReservedTableEntry { .. })
    ));
}

#[test]
fn validate_rf64_replaces_all_placeholders_above_4gb() {
    let data_len: u64 = 4_500_000_000;
    let bext_len: u64 = 4_300_000_000;
    let ds64 = Ds64Chunk {
        riff_size: 4 + (8 + 40) + (8 + 16) + (8 + bext_len) + (8 + data_len),
        data_size: data_len,
        sample_count: data_len / 4,
        table: vec![ChunkSizeEntry::new(FourCc(*b"bext"), bext_len)],
    };
    let total_file = 8 + ds64.riff_size;
    let view = ContainerHeaderView {
        container_id: FourCc(*b"RF64"),
        declared_container_size_u32: placeholder_u32(),
        form_type: FourCc(*b"WAVE"),
        ds64: Some(ds64),
        chunks: vec![
            RawChunkHeader::new(FourCc(*b"ds64"), 40, 12),
            RawChunkHeader::new(FourCc(*b"fmt "), 16, 60),
            RawChunkHeader::new(FourCc(*b"bext"), placeholder_u32(), 84),
            RawChunkHeader::new(FourCc(*b"data"), placeholder_u32(), 84 + 8 + bext_len),
        ],
        actual_file_bytes: total_file,
    };
    let report = validate_and_resolve(&view);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.container_kind, ContainerKind::Rf64);
        assert_eq!(r.effective_data_size, data_len);
        assert!(r.requires_64bit_container);
        assert!(r.replaced_placeholders.contains(&FourCc(*b"RF64")));
        assert!(r.replaced_placeholders.contains(&FourCc(*b"bext")));
        assert!(r.replaced_placeholders.contains(&FourCc(*b"data")));
    }
}

#[test]
fn validate_bw64_rejects_ds64_not_first() {
    let ds64 = Ds64Chunk {
        riff_size: 64,
        data_size: 16,
        sample_count: 4,
        table: vec![],
    };
    let view = ContainerHeaderView {
        container_id: FourCc(*b"BW64"),
        declared_container_size_u32: placeholder_u32(),
        form_type: FourCc(*b"WAVE"),
        ds64: Some(ds64),
        chunks: vec![
            RawChunkHeader::new(FourCc(*b"fmt "), 16, 12),
            RawChunkHeader::new(FourCc(*b"ds64"), 28, 36),
        ],
        actual_file_bytes: 72,
    };
    assert!(matches!(
        validate_and_resolve(&view),
        Err(Rf64SpecError::Ds64NotFirstChunk { .. })
    ));
}

#[test]
fn validate_bw64_rejects_placeholder_without_table_entry() {
    let ds64 = Ds64Chunk {
        riff_size: 4 + (8 + 28) + (8 + 16) + (8 + 4),
        data_size: 4,
        sample_count: 1,
        table: vec![],
    };
    let view = ContainerHeaderView {
        container_id: FourCc(*b"BW64"),
        declared_container_size_u32: placeholder_u32(),
        form_type: FourCc(*b"WAVE"),
        ds64: Some(ds64.clone()),
        chunks: vec![
            RawChunkHeader::new(FourCc(*b"ds64"), 28, 12),
            RawChunkHeader::new(FourCc(*b"chna"), placeholder_u32(), 48),
            RawChunkHeader::new(FourCc(*b"data"), 4, 72),
        ],
        actual_file_bytes: 8 + ds64.riff_size,
    };
    assert!(matches!(
        validate_and_resolve(&view),
        Err(Rf64SpecError::PlaceholderMissingTableEntry { .. })
    ));
}

#[test]
fn validate_riff_rejects_placeholder_and_accepts_valid_small_file() {
    let invalid = ContainerHeaderView {
        container_id: FourCc(*b"RIFF"),
        declared_container_size_u32: placeholder_u32(),
        form_type: FourCc(*b"WAVE"),
        ds64: None,
        chunks: vec![RawChunkHeader::new(FourCc(*b"data"), 16, 12)],
        actual_file_bytes: 36,
    };
    assert!(matches!(
        validate_and_resolve(&invalid),
        Err(Rf64SpecError::UnexpectedContainerPlaceholder {
            kind: ContainerKind::Riff
        })
    ));

    let valid = ContainerHeaderView {
        container_id: FourCc(*b"RIFF"),
        declared_container_size_u32: 4 + (8 + 16) + (8 + 100),
        form_type: FourCc(*b"WAVE"),
        ds64: None,
        chunks: vec![
            RawChunkHeader::new(FourCc(*b"fmt "), 16, 12),
            RawChunkHeader::new(FourCc(*b"data"), 100, 36),
        ],
        actual_file_bytes: 8 + 4 + 24 + 108,
    };
    let res = validate_and_resolve(&valid);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.effective_data_size, 100);
        assert!(r.replaced_placeholders.is_empty());
        assert!(!r.requires_64bit_container);
    }
}

#[test]
fn plan_container_upgrade_and_downgrade() {
    let mut extras = BTreeMap::new();
    extras.insert(FourCc(*b"chna"), 64);
    let down = plan_container_header(ContainerKind::Bw64, 1024, 256, 64, &extras);
    assert!(down.is_ok());
    if let Ok(p) = down {
        assert_eq!(p.target_kind, ContainerKind::Riff);
        assert!(p.emit_junk_placeholder);
        assert!(!p.emit_ds64);
    }

    extras.insert(FourCc(*b"axml"), 4_300_000_000);
    let up = plan_container_header(ContainerKind::Bw64, 4_300_000_200, 1024, 256, &extras);
    assert!(up.is_ok());
    if let Ok(p) = up {
        assert_eq!(p.target_kind, ContainerKind::Bw64);
        assert!(p.emit_ds64);
        assert_eq!(p.container_size_field, placeholder_u32());
        assert_eq!(p.data_size_field, 1024);
        assert_eq!(p.ds64.as_ref().map(|d| d.table.len()), Some(1));
    }
}

#[test]
fn sample_count_and_padding_validation() {
    assert!(validate_frame_sample_count(400, 8, 50).is_ok());
    assert!(matches!(
        validate_frame_sample_count(400, 0, 50),
        Err(Rf64SpecError::InvalidSampleCount { .. })
    ));
    assert!(matches!(
        validate_frame_sample_count(401, 8, 50),
        Err(Rf64SpecError::InvalidSampleCount { .. })
    ));
    assert_eq!(padded_chunk_total_bytes(5), Ok(14));
    assert_eq!(padded_chunk_total_bytes(6), Ok(14));
    assert_eq!(
        expected_min_container_payload(ds64_min_payload_bytes() + 8, 108, 0),
        Ok(148)
    );
}
