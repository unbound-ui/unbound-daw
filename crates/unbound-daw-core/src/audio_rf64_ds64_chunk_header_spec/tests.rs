#[path = "mod.rs"]
mod audio_rf64_ds64_chunk_header_spec;

use audio_rf64_ds64_chunk_header_spec::{
    ContainerKind, Ds64Chunk, Ds64TableEntry, FourCc, OverflowReason, Rf64ContainerHeader,
    Rf64Ds64Error, Rf64Policy, SizeResolution, aligned_chunk_payload_size,
    aligned_chunk_total_bytes, can_ds64_downgrade_to_riff, chunk_padding_len,
    encode_junk_placeholder, inspect_ds64_header, plan_container_encoding,
    promote_junk_header_to_ds64, try_downgrade_ds64_to_riff, validate_chunk_padding,
};

#[test]
fn ds64_encode_decode_roundtrip_with_extra_table() {
    let policy = Rf64Policy {
        require_sample_count_match: true,
        block_align: Some(8),
        ..Rf64Policy::default()
    };
    let cue_id = FourCc::from_bytes(*b"cue ").ok();
    let list_id = FourCc::from_bytes(*b"LIST").ok();
    assert!(cue_id.is_some());
    assert!(list_id.is_some());
    let (Some(cue_id), Some(list_id)) = (cue_id, list_id) else {
        return;
    };

    let data_size64 = 5_000_000_000u64;
    let sample_count64 = data_size64 / 8;
    let cue_entry = Ds64TableEntry::new(cue_id, 1024).ok();
    let list_entry = Ds64TableEntry::new(list_id, 4096).ok();
    let (Some(cue_entry), Some(list_entry)) = (cue_entry, list_entry) else {
        return;
    };

    let ds64_payload_with_hdr = 8u64 + 28 + 24;
    let extra_total = (8u64 + 1024) + (8u64 + 4096);
    let riff_size64 = 4u64 + ds64_payload_with_hdr + (8 + data_size64) + extra_total;
    let mut ds64 = Ds64Chunk::new(
        riff_size64,
        data_size64,
        sample_count64,
        vec![list_entry, cue_entry],
    );
    assert!(ds64.canonicalize_table().is_ok());
    assert_eq!(ds64.table[0].chunk_id, list_id);
    assert_eq!(ds64.table[1].chunk_id, cue_id);

    let encoded = ds64.encode();
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return;
    };
    assert_eq!(bytes.len(), 60);

    let decoded = Ds64Chunk::decode(&bytes, &policy);
    assert!(decoded.is_ok());
    let Ok(parsed) = decoded else {
        return;
    };
    assert_eq!(parsed, ds64);
    assert_eq!(parsed.fingerprint_fnv1a64(), ds64.fingerprint_fnv1a64());

    let report = inspect_ds64_header(&parsed, Some(riff_size64 + 8), &policy);
    assert!(report.is_ok());
    let Ok(rep) = report else {
        return;
    };
    assert_eq!(rep.container_kind, ContainerKind::Rf64);
    assert!(rep.uses_u32_sentinel);
    assert!(!rep.can_downgrade_to_riff);
    assert_eq!(rep.padding_bytes_required, 0);
}

#[test]
fn overflow_promotion_and_safe_downgrade_fallback() {
    let policy = Rf64Policy {
        safety_margin_bytes: 1024,
        allow_downgrade_to_riff: true,
        ..Rf64Policy::default()
    };

    let small_res = plan_container_encoding(48_000 * 4, 48_000, &[], 44, false, &policy);
    assert!(matches!(small_res, Ok(SizeResolution::StandardRiff { .. })));

    let margin_data = u64::from(u32::MAX) - 512;
    let margin_res = plan_container_encoding(margin_data, margin_data / 4, &[], 44, false, &policy);
    assert!(matches!(
        margin_res,
        Ok(SizeResolution::PromotedRf64 { .. })
    ));
    if let Ok(SizeResolution::PromotedRf64 { reasons, .. }) = margin_res {
        assert!(reasons.contains(&OverflowReason::SafetyMarginReached));
    }

    let forced_res = plan_container_encoding(1024, 256, &[], 44, true, &policy);
    assert!(matches!(
        forced_res,
        Ok(SizeResolution::PromotedRf64 { .. })
    ));
    if let Ok(SizeResolution::PromotedRf64 { ds64, reasons, .. }) = forced_res {
        assert!(reasons.contains(&OverflowReason::ForceRf64Policy));
        assert!(can_ds64_downgrade_to_riff(&ds64));
        let downgraded = try_downgrade_ds64_to_riff(&ds64, &policy);
        assert!(matches!(
            downgraded,
            Ok(SizeResolution::DowngradedRiff {
                data_size32: 1024,
                ..
            })
        ));
    }

    let huge_data = u64::from(u32::MAX) + 64;
    let huge_res = plan_container_encoding(huge_data, huge_data / 4, &[], 44, false, &policy);
    if let Ok(SizeResolution::PromotedRf64 { ds64, .. }) = huge_res {
        assert!(!can_ds64_downgrade_to_riff(&ds64));
        let err = try_downgrade_ds64_to_riff(&ds64, &policy);
        assert!(matches!(
            err,
            Err(Rf64Ds64Error::DowngradeDisallowed { .. })
        ));
        if let Err(e) = err {
            assert!(e.message_zh().contains("无法回退"));
        }
    } else {
        assert!(huge_res.is_ok());
    }
}

#[test]
fn junk_placeholder_in_place_promotion_to_rf64() {
    let policy = Rf64Policy::default();
    let junk = encode_junk_placeholder(28);
    assert!(junk.is_ok());
    let Ok(junk_bytes) = junk else {
        return;
    };

    let mut header = Vec::new();
    header.extend_from_slice(b"RIFF");
    header.extend_from_slice(&1000u32.to_le_bytes());
    header.extend_from_slice(b"WAVE");
    header.extend_from_slice(&junk_bytes);
    header.extend_from_slice(b"fmt ");
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&[0u8; 16]);
    header.extend_from_slice(b"data");
    header.extend_from_slice(&u32::MAX.to_le_bytes());

    let data_size64 = u64::from(u32::MAX) + 4096;
    let riff_size64 = 4 + 36 + 24 + 8 + data_size64;
    let ds64 = Ds64Chunk::new(riff_size64, data_size64, data_size64 / 4, Vec::new());
    let promoted = promote_junk_header_to_ds64(&mut header, &ds64, &policy);
    assert!(promoted.is_ok());

    let decoded = Rf64ContainerHeader::decode_prefix(&header, &policy);
    assert!(decoded.is_ok());
    let Ok(parsed) = decoded else {
        return;
    };
    assert_eq!(parsed.container_kind, ContainerKind::Rf64);
    assert_eq!(parsed.riff_size32, u32::MAX);
    assert_eq!(parsed.data_size32, u32::MAX);
    assert!(parsed.fmt_chunk_seen);
    assert_eq!(parsed.ds64, Some(ds64));
}

#[test]
fn chunk_alignment_and_padding_validation() {
    assert_eq!(chunk_padding_len(100), 0);
    assert_eq!(chunk_padding_len(101), 1);
    assert_eq!(aligned_chunk_payload_size(101), Ok(102));
    assert_eq!(aligned_chunk_total_bytes(101), Ok(110));

    let Ok(id) = FourCc::from_bytes(*b"data") else {
        return;
    };
    assert!(validate_chunk_padding(id, 100, &[], true).is_ok());
    assert!(validate_chunk_padding(id, 101, &[0], true).is_ok());
    assert!(matches!(
        validate_chunk_padding(id, 101, &[], true),
        Err(Rf64Ds64Error::MissingPaddingByte { .. })
    ));
    let nz = validate_chunk_padding(id, 101, &[0x55], true);
    assert!(matches!(
        nz,
        Err(Rf64Ds64Error::NonZeroPaddingByte { byte: 0x55, .. })
    ));
    assert!(validate_chunk_padding(id, 101, &[0x55], false).is_ok());
}

#[test]
fn validation_rejects_malformed_ds64_and_returns_chinese_errors() {
    let policy = Rf64Policy {
        require_sample_count_match: true,
        block_align: Some(4),
        max_table_entries: 4,
        ..Rf64Policy::default()
    };

    let short = Ds64Chunk::decode(&[0u8; 10], &policy);
    assert!(matches!(short, Err(Rf64Ds64Error::BufferTooShort { .. })));
    if let Err(e) = short {
        assert!(e.message_zh().contains("缓冲区长度不足"));
    }

    let mut bad_id = vec![0u8; 36];
    bad_id[0..4].copy_from_slice(b"fmt ");
    let err_id = Ds64Chunk::decode(&bad_id, &policy);
    assert!(matches!(
        err_id,
        Err(Rf64Ds64Error::UnexpectedChunkId { .. })
    ));

    let mut mismatch = vec![0u8; 36];
    mismatch[0..4].copy_from_slice(b"ds64");
    mismatch[4..8].copy_from_slice(&28u32.to_le_bytes());
    mismatch[8..16].copy_from_slice(&500u64.to_le_bytes());
    mismatch[16..24].copy_from_slice(&400u64.to_le_bytes());
    mismatch[24..32].copy_from_slice(&99u64.to_le_bytes());
    mismatch[32..36].copy_from_slice(&0u32.to_le_bytes());
    let err_sample = Ds64Chunk::decode(&mismatch, &policy);
    assert!(matches!(
        err_sample,
        Err(Rf64Ds64Error::SampleCountMismatch { .. })
    ));
    if let Err(e) = err_sample {
        assert!(e.message_zh().contains("采样帧数与数据长度不一致"));
    }

    let Ok(data_id) = FourCc::from_bytes(*b"data") else {
        return;
    };
    let reserved = Ds64TableEntry::new(data_id, 128);
    assert!(matches!(
        reserved,
        Err(Rf64Ds64Error::ReservedTableEntryId { .. })
    ));
    if let Err(e) = reserved {
        assert!(e.message_zh().contains("保留块标识"));
    }

    let Ok(junk_id) = FourCc::from_bytes(*b"JUNK") else {
        return;
    };
    let dup = Ds64Chunk::new(
        1024,
        100,
        25,
        vec![
            Ds64TableEntry {
                chunk_id: junk_id,
                chunk_size: 16,
            },
            Ds64TableEntry {
                chunk_id: junk_id,
                chunk_size: 32,
            },
        ],
    );
    let err_dup = dup.validate(&policy);
    assert!(matches!(
        err_dup,
        Err(Rf64Ds64Error::DuplicateTableEntryId { .. })
    ));
    if let Err(e) = err_dup {
        assert!(e.message_zh().contains("重复"));
    }

    let small_riff = Ds64Chunk::new(100, 200, 50, Vec::new());
    let err_riff = small_riff.validate(&policy);
    assert!(matches!(
        err_riff,
        Err(Rf64Ds64Error::RiffSmallerThanData { .. })
    ));
    if let Err(e) = err_riff {
        assert!(e.message_zh().contains("riffSize64"));
    }
}

#[test]
fn container_prefix_sentinel_rules_enforced() {
    let policy = Rf64Policy::default();
    let Ok(wave) = FourCc::from_bytes(*b"WAVE") else {
        return;
    };
    let bad_riff = Rf64ContainerHeader {
        container_kind: ContainerKind::Riff,
        riff_size32: u32::MAX,
        form_type: wave,
        ds64: None,
        fmt_chunk_seen: false,
        data_size32: 100,
    };
    assert!(matches!(
        bad_riff.encode_prefix(&policy),
        Err(Rf64Ds64Error::UnexpectedSentinelInRiff { .. })
    ));

    let bad_rf64 = Rf64ContainerHeader {
        container_kind: ContainerKind::Rf64,
        riff_size32: 1024,
        form_type: wave,
        ds64: Some(Ds64Chunk::new(1024, 100, 25, Vec::new())),
        fmt_chunk_seen: false,
        data_size32: u32::MAX,
    };
    assert!(matches!(
        bad_rf64.encode_prefix(&policy),
        Err(Rf64Ds64Error::SentinelRequiredInRf64 { .. })
    ));

    let good_rf64 = Rf64ContainerHeader {
        container_kind: ContainerKind::Rf64,
        riff_size32: u32::MAX,
        form_type: wave,
        ds64: Some(Ds64Chunk::new(1024, 100, 25, Vec::new())),
        fmt_chunk_seen: false,
        data_size32: u32::MAX,
    };
    let encoded = good_rf64.encode_prefix(&policy);
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return;
    };
    let decoded = Rf64ContainerHeader::decode_prefix(&bytes, &policy);
    assert!(decoded.is_ok());
}

#[test]
fn display_labels_and_ds64_padding_flag_cover_helpers() {
    assert_eq!(ContainerKind::Riff.label_zh(), "标准 RIFF/WAVE");
    assert_eq!(ContainerKind::Rf64.label_zh(), "超大文件 RF64/WAVE");
    assert_eq!(
        OverflowReason::RiffExceedsU32.label_zh(),
        "RIFF 总尺寸超过 32 位上限"
    );
    let ds64 = Ds64Chunk::new(1024, 256, 64, Vec::new());
    assert_eq!(ds64.needs_padding(), Ok(false));
}
