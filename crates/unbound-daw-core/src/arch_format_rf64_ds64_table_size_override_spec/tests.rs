use std::collections::BTreeMap;

use super::{
    ChunkRecord, ContainerMagic, ContainerSnapshot, DowngradeAction, DowngradePolicy, Ds64Header,
    Ds64SpecError, FourCc, OverrideResolutionSource, apply_downgrade_transform, assess_downgrade,
    check_u32_boundary_upgrade, compute_padded_chunk_bytes, compute_total_container_bytes,
    decode_ds64_payload, encode_ds64_payload, validate_and_resolve,
};

fn build_sample_rf64_snapshot(
    riff_size: u64,
    data_size: u64,
    sample_count: u64,
    extra_id: FourCc,
    extra_size: u64,
) -> ContainerSnapshot {
    let mut ds64 = Ds64Header::new(riff_size, data_size, sample_count);
    let _ = ds64.insert_table_entry(extra_id, extra_size);
    let ds64_id = FourCc::from_ascii_str("ds64").ok();
    let fmt_id = FourCc::from_ascii_str("fmt ").ok();
    let data_id = FourCc::from_ascii_str("data").ok();
    let mut chunks = Vec::new();
    if let Some(id) = ds64_id {
        chunks.push(ChunkRecord {
            id,
            header_size_field: 40,
            physical_size: 40,
        });
    }
    if let Some(id) = fmt_id {
        chunks.push(ChunkRecord {
            id,
            header_size_field: 16,
            physical_size: 16,
        });
    }
    if let Some(id) = data_id {
        chunks.push(ChunkRecord {
            id,
            header_size_field: u32::MAX,
            physical_size: data_size,
        });
    }
    chunks.push(ChunkRecord {
        id: extra_id,
        header_size_field: u32::MAX,
        physical_size: extra_size,
    });
    ContainerSnapshot {
        magic: ContainerMagic::Rf64,
        outer_header_size: u32::MAX,
        file_size_bytes: riff_size + 8,
        ds64_position_index: Some(0),
        ds64: Some(ds64),
        chunks,
    }
}

#[test]
fn test_ds64_encode_decode_roundtrip_and_deterministic_order() {
    let b_id = FourCc::from_ascii_str("bext").ok();
    let c_id = FourCc::from_ascii_str("cue ").ok();
    assert!(b_id.is_some() && c_id.is_some());
    if let (Some(bext), Some(cue)) = (b_id, c_id) {
        let mut header = Ds64Header::new(5_000_000_000, 4_900_000_000, 1_225_000_000);
        assert!(header.insert_table_entry(cue, 64_000).is_ok());
        assert!(header.insert_table_entry(bext, 1_024).is_ok());
        let encoded = encode_ds64_payload(&header);
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes.len(), 28 + 2 * 12);
            let decoded = decode_ds64_payload(&bytes);
            assert_eq!(decoded, Ok(header));
        }
    }
}

#[test]
fn test_ds64_rejects_reserved_and_duplicate_entries() {
    let data_id = FourCc::from_ascii_str("data").ok();
    let bext_id = FourCc::from_ascii_str("bext").ok();
    if let (Some(data), Some(bext)) = (data_id, bext_id) {
        let mut header = Ds64Header::new(1000, 500, 100);
        assert_eq!(
            header.insert_table_entry(data, 500),
            Err(Ds64SpecError::ReservedTableTarget("data".to_owned()))
        );
        assert!(header.insert_table_entry(bext, 100).is_ok());
        assert_eq!(
            header.insert_table_entry(bext, 200),
            Err(Ds64SpecError::DuplicateTableEntry("bext".to_owned()))
        );
    }
}

#[test]
fn test_decode_rejects_truncated_and_trailing_bytes() {
    assert_eq!(
        decode_ds64_payload(&[0u8; 16]),
        Err(Ds64SpecError::SerializationTruncated {
            expected: 28,
            actual: 16
        })
    );
    let mut bytes = vec![0u8; 29];
    bytes[8] = 0;
    assert_eq!(
        decode_ds64_payload(&bytes),
        Err(Ds64SpecError::InvalidDs64PayloadSize(29))
    );
}

#[test]
fn test_validate_rf64_large_file_with_table_override() {
    let cue = FourCc::from_ascii_str("cue ");
    assert!(cue.is_ok());
    if let Ok(cue_id) = cue {
        let data_size = 4_500_000_000u64;
        let extra_size = 5_000_000u64;
        let riff_size = data_size + extra_size + 128;
        let snapshot =
            build_sample_rf64_snapshot(riff_size, data_size, 900_000_000, cue_id, extra_size);
        let report = validate_and_resolve(&snapshot, DowngradePolicy::DowngradeToRiffWhenSafe);
        assert!(report.is_ok());
        if let Ok(r) = report {
            assert!(r.is_valid);
            assert_eq!(r.effective_riff_size, riff_size);
            assert_eq!(r.effective_data_size, data_size);
            assert_eq!(
                r.resolved_chunks[2].source,
                OverrideResolutionSource::Ds64PrimaryField
            );
            assert_eq!(
                r.resolved_chunks[3].source,
                OverrideResolutionSource::Ds64TableEntry
            );
            assert!(!r.downgrade_assessment.safe_to_downgrade);
            assert_eq!(r.downgrade_assessment.action, DowngradeAction::NoChange);
        }
    }
}

#[test]
fn test_validate_rejects_ds64_not_first_and_missing_override() {
    let cue = FourCc::from_ascii_str("cue ");
    if let Ok(cue_id) = cue {
        let mut snapshot = build_sample_rf64_snapshot(5000, 4000, 1000, cue_id, 500);
        snapshot.ds64_position_index = Some(1);
        assert_eq!(
            validate_and_resolve(&snapshot, DowngradePolicy::PreserveExtended),
            Err(Ds64SpecError::Ds64NotFirstChunk(1))
        );
        snapshot.ds64_position_index = Some(0);
        if let Some(ds64) = snapshot.ds64.as_mut() {
            ds64.table.clear();
        }
        assert_eq!(
            validate_and_resolve(&snapshot, DowngradePolicy::PreserveExtended),
            Err(Ds64SpecError::MissingTableOverride("cue ".to_owned()))
        );
    }
}

#[test]
fn test_safe_downgrade_replaces_ds64_with_junk_and_restores_u32_headers() {
    let bext = FourCc::from_ascii_str("bext");
    if let Ok(bext_id) = bext {
        let snapshot = build_sample_rf64_snapshot(2000, 1000, 250, bext_id, 500);
        let assessment = assess_downgrade(&snapshot, DowngradePolicy::DowngradeToRiffWhenSafe);
        assert!(assessment.safe_to_downgrade);
        assert_eq!(
            assessment.action,
            DowngradeAction::ConvertToRiffReplaceDs64WithJunk {
                new_riff_size: 2000,
                junk_payload_bytes: 40,
            }
        );
        let downgraded =
            apply_downgrade_transform(&snapshot, DowngradePolicy::DowngradeToRiffWhenSafe);
        assert!(downgraded.is_ok());
        if let Ok(out) = downgraded {
            assert_eq!(out.magic, ContainerMagic::Riff);
            assert_eq!(out.outer_header_size, 2000);
            assert!(out.ds64.is_none());
            assert_eq!(out.chunks[0].id.as_str(), "JUNK");
            assert_eq!(out.chunks[2].header_size_field, 1000);
            assert_eq!(out.chunks[3].header_size_field, 500);
        }
    }
}

#[test]
fn test_strict_policy_blocks_downgrade_with_non_empty_table() {
    let bext = FourCc::from_ascii_str("bext");
    if let Ok(bext_id) = bext {
        let snapshot = build_sample_rf64_snapshot(2000, 1000, 250, bext_id, 500);
        let err = apply_downgrade_transform(&snapshot, DowngradePolicy::StrictRejectDowngrade);
        assert!(matches!(err, Err(Ds64SpecError::DowngradeBlocked(_))));
        if let Err(e) = err {
            let msg = e.to_string();
            assert!(msg.contains("禁止降级为标准 RIFF 容器"));
            assert!(msg.contains("非空 ds64 块表"));
        }
    }
}

#[test]
fn test_padding_total_size_and_boundary_upgrade() {
    assert_eq!(compute_padded_chunk_bytes(11), Ok(20));
    assert_eq!(compute_padded_chunk_bytes(12), Ok(20));
    let fmt = FourCc::from_ascii_str("fmt ").ok();
    let data = FourCc::from_ascii_str("data").ok();
    if let (Some(fmt_id), Some(data_id)) = (fmt, data) {
        let chunks = vec![
            super::ResolvedChunkSize {
                id: fmt_id,
                resolved_size: 16,
                source: OverrideResolutionSource::Header32,
                padding_byte: 0,
            },
            super::ResolvedChunkSize {
                id: data_id,
                resolved_size: 15,
                source: OverrideResolutionSource::Header32,
                padding_byte: 1,
            },
        ];
        assert_eq!(compute_total_container_bytes(&chunks), Ok(52));
    }
    let mut extras = BTreeMap::new();
    assert!(!check_u32_boundary_upgrade(1000, 500, &extras));
    if let Ok(id) = FourCc::from_ascii_str("bext") {
        extras.insert(id, u64::from(u32::MAX));
        assert!(check_u32_boundary_upgrade(1000, 500, &extras));
    }
}

#[test]
fn test_bw64_magic_and_error_messages_are_chinese() {
    assert_eq!(
        ContainerMagic::from_four_bytes(*b"BW64"),
        Ok(ContainerMagic::Bw64)
    );
    assert!(ContainerMagic::Bw64.is_extended_64());
    let err = ContainerMagic::from_four_bytes(*b"XXXX");
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的音频容器魔数标识"));
    }
    let bad_cc = FourCc::from_ascii_str("ab");
    if let Err(e) = bad_cc {
        assert!(e.to_string().contains("块标识 FourCC 非法"));
    }
}
