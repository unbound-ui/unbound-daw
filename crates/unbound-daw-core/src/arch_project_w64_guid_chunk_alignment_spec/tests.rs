use super::{
    W64AuditPolicy, W64ChunkHeader, W64ChunkKind, W64Guid, W64LayoutPlanner, W64OffsetError,
    W64RootHeader, W64StreamCursor, align_up, audit_chunk_layout, padding_for, verify_zero_padding,
};

#[test]
fn guid_canonical_roundtrip_and_classification() {
    let known = [
        (W64Guid::riff(), W64ChunkKind::Riff),
        (W64Guid::wave(), W64ChunkKind::Wave),
        (W64Guid::fmt_chunk(), W64ChunkKind::Fmt),
        (W64Guid::fact_chunk(), W64ChunkKind::Fact),
        (W64Guid::data_chunk(), W64ChunkKind::Data),
        (W64Guid::list_chunk(), W64ChunkKind::List),
        (W64Guid::junk_chunk(), W64ChunkKind::Junk),
        (W64Guid::bext_chunk(), W64ChunkKind::Bext),
    ];
    for (guid, expected_kind) in known {
        assert_eq!(guid.classify(), expected_kind);
        let text = guid.to_canonical_string();
        let parsed = W64Guid::parse_canonical_string(&format!("{{{text}}}"));
        assert_eq!(parsed, Ok(guid));
    }

    let custom_bytes = [
        0x10, 0x20, 0x30, 0x40, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0x01,
        0x02,
    ];
    let custom = W64Guid::from_bytes(custom_bytes);
    assert_eq!(custom.classify(), W64ChunkKind::Unknown);
    assert_eq!(W64Guid::parse_canonical_string("not-a-guid").is_err(), true);
}

#[test]
fn root_and_chunk_header_codec_roundtrip() {
    let root = match W64RootHeader::new(5_000_000_000) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(root.requires_64bit_addressing(), true);
    let encoded_root = root.encode();
    assert_eq!(W64RootHeader::decode(&encoded_root), Ok(root));

    let header = match W64ChunkHeader::new(W64Guid::fmt_chunk(), 18) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(header.total_size, 42);
    assert_eq!(header.aligned_span(), Ok(48));
    assert_eq!(header.padding_bytes(), Ok(6));
    let encoded_chunk = header.encode();
    assert_eq!(W64ChunkHeader::decode(&encoded_chunk), Ok(header));
    assert_eq!(
        W64ChunkHeader::decode(&encoded_chunk[..10]),
        Err(W64OffsetError::HeaderTruncated {
            expected: 24,
            available: 10,
        })
    );
}

#[test]
fn alignment_and_zero_padding_helpers() {
    assert_eq!(align_up(0, 8), Ok(0));
    assert_eq!(align_up(24, 8), Ok(24));
    assert_eq!(align_up(25, 8), Ok(32));
    assert_eq!(padding_for(25, 8), Ok(7));
    assert_eq!(padding_for(40, 8), Ok(0));
    assert_eq!(
        align_up(16, 6),
        Err(W64OffsetError::InvalidAlignmentPower { alignment: 6 })
    );
    assert_eq!(verify_zero_padding(&[0, 0, 0], 64), Ok(()));
    assert_eq!(
        verify_zero_padding(&[0, 0x0a, 0], 64),
        Err(W64OffsetError::NonZeroPadding {
            offset: 65,
            byte_value: 0x0a,
        })
    );
}

#[test]
fn layout_planner_handles_multi_gigabyte_stream_offsets() {
    let mut planner = W64LayoutPlanner::new();
    let six_gib = 6_u64 * 1024 * 1024 * 1024 + 3;
    planner
        .push_chunk(W64Guid::fmt_chunk(), 18)
        .push_chunk(W64Guid::fact_chunk(), 4)
        .push_chunk(W64Guid::data_chunk(), six_gib);
    let plan = match planner.finalize(W64AuditPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.root_header.requires_64bit_addressing(), true);
    assert_eq!(plan.chunks.len(), 3);
    assert_eq!(plan.chunks[0].header_offset, 40);
    assert_eq!(plan.chunks[0].padding_bytes, 6);
    assert_eq!(plan.chunks[1].header_offset, 88);
    assert_eq!(plan.chunks[1].padding_bytes, 4);
    assert_eq!(plan.chunks[2].header_offset, 120);
    assert_eq!(plan.chunks[2].payload_offset, 144);
    assert_eq!(plan.chunks[2].padding_bytes, 5);
    assert_eq!(plan.total_padding_bytes, 15);
    assert_ne!(plan.fingerprint, 0);
}

#[test]
fn audit_rejects_overlap_duplicate_missing_and_unknown_strict() {
    let fmt = match W64ChunkHeader::new(W64Guid::fmt_chunk(), 16) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let data = match W64ChunkHeader::new(W64Guid::data_chunk(), 64) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let policy = W64AuditPolicy::default();

    let missing_data = audit_chunk_layout(80, 80, &[(40, fmt)], policy);
    assert_eq!(
        missing_data,
        Err(W64OffsetError::MissingRequiredChunk {
            chunk_kind: W64ChunkKind::Data.label().to_string(),
        })
    );

    let overlap = audit_chunk_layout(168, 168, &[(40, fmt), (72, data)], policy);
    assert_eq!(
        overlap,
        Err(W64OffsetError::ChunkOverlap {
            previous_end: 80,
            next_start: 72,
        })
    );

    let duplicate_fmt = audit_chunk_layout(208, 208, &[(40, fmt), (80, fmt), (120, data)], policy);
    assert_eq!(
        duplicate_fmt,
        Err(W64OffsetError::DuplicateSingletonChunk {
            chunk_kind: W64ChunkKind::Fmt.label().to_string(),
        })
    );

    let unaligned = audit_chunk_layout(176, 176, &[(40, fmt), (84, data)], policy);
    assert_eq!(
        unaligned,
        Err(W64OffsetError::UnalignedOffset {
            offset: 84,
            alignment: 8,
        })
    );

    let custom_guid = W64Guid::from_bytes([1; 16]);
    let custom = match W64ChunkHeader::new(custom_guid, 8) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let strict_policy = W64AuditPolicy {
        allow_unknown_chunks: false,
        ..W64AuditPolicy::default()
    };
    let unknown_err = audit_chunk_layout(
        200,
        200,
        &[(40, fmt), (80, custom), (112, data)],
        strict_policy,
    );
    assert_eq!(
        unknown_err,
        Err(W64OffsetError::UnknownChunkDisallowed {
            guid: custom_guid.to_canonical_string(),
        })
    );
}

#[test]
fn stream_cursor_seeks_past_four_gib_and_plans_blocks() {
    let payload_bytes = 5_u64 * 1024 * 1024 * 1024;
    let mut cursor = match W64StreamCursor::new(144, payload_bytes, 2, 24) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(cursor.bytes_per_frame(), 6);
    let target_frame = 800_000_000_u64;
    let offset = match cursor.seek_frame(target_frame) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(offset, 144 + target_frame * 6);
    assert!(offset > (1_u64 << 32));
    assert_eq!(cursor.stream_offset_to_frame(offset), Ok(target_frame));

    let window = match cursor.plan_next_read(1024) {
        Ok(Some(value)) => value,
        other => {
            assert_eq!(format!("{other:?}"), "Some(W64ReadWindow)");
            return;
        }
    };
    assert_eq!(window.start_frame, target_frame);
    assert_eq!(window.frame_count, 1024);
    assert_eq!(window.byte_length, 6144);
    assert_eq!(cursor.current_frame(), target_frame + 1024);
    assert_eq!(cursor.plan_next_read(0), Err(W64OffsetError::ZeroBlockSize));
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let samples = [
        W64OffsetError::InvalidRootGuid {
            found: "0000".to_string(),
        },
        W64OffsetError::UnalignedOffset {
            offset: 12,
            alignment: 8,
        },
        W64OffsetError::ZeroBlockSize,
        W64OffsetError::MissingRequiredChunk {
            chunk_kind: W64ChunkKind::Fmt.label().to_string(),
        },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
