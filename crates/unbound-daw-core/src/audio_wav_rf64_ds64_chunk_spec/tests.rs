use super::*;

fn sample_ds64() -> Ds64Payload {
    Ds64Payload {
        riff_size: 5_000_000_120,
        data_size: 5_000_000_000,
        sample_count: 1_250_000_000,
        table: vec![
            ChunkSizeEntry {
                chunk_id: *b"bext",
                chunk_size: 602,
            },
            ChunkSizeEntry {
                chunk_id: *b"cue ",
                chunk_size: 4_294_967_300,
            },
        ],
    }
}

#[test]
fn threshold_switching_covers_riff_overflow_margin_and_force() {
    let default_policy = SwitchPolicy::default();

    let stay = decide_container_format(4096, 2048, &[], default_policy);
    assert_eq!(stay.format, ContainerFormat::Riff);
    assert_eq!(stay.reason, SwitchReason::WithinRiffLimit);
    assert!(!stay.requires_ds64);
    assert_eq!(stay.header_riff_size_field, 4096);
    assert_eq!(stay.header_data_size_field, 2048);

    let riff_over = decide_container_format(u64::from(u32::MAX) + 1, 1024, &[], default_policy);
    assert_eq!(riff_over.format, ContainerFormat::Rf64);
    assert_eq!(riff_over.reason, SwitchReason::RiffSizeOverflow);
    assert!(riff_over.requires_ds64);
    assert_eq!(riff_over.header_riff_size_field, size_sentinel_u32());

    let data_over = decide_container_format(1024, u64::from(u32::MAX) + 16, &[], default_policy);
    assert_eq!(data_over.format, ContainerFormat::Rf64);
    assert_eq!(data_over.reason, SwitchReason::DataSizeOverflow);

    let table_over = decide_container_format(1024, 512, &[u64::from(u32::MAX) + 8], default_policy);
    assert_eq!(table_over.format, ContainerFormat::Rf64);
    assert_eq!(table_over.reason, SwitchReason::TableChunkOverflow);

    let margin_policy = SwitchPolicy {
        safety_margin_bytes: 1_000_000,
        force_rf64: false,
    };
    let margin_hit =
        decide_container_format(u64::from(u32::MAX) - 500_000, 1024, &[], margin_policy);
    assert_eq!(margin_hit.format, ContainerFormat::Rf64);
    assert_eq!(margin_hit.reason, SwitchReason::MarginThresholdReached);

    let forced_policy = SwitchPolicy {
        safety_margin_bytes: 0,
        force_rf64: true,
    };
    let forced = decide_container_format(1024, 512, &[], forced_policy);
    assert_eq!(forced.format, ContainerFormat::Rf64);
    assert_eq!(forced.reason, SwitchReason::ForcedRf64);
}

#[test]
fn ds64_payload_and_chunk_roundtrip_and_fingerprint() {
    let payload = sample_ds64();
    let encoded_payload = encode_ds64_payload(&payload);
    assert!(encoded_payload.is_ok());
    let payload_bytes = encoded_payload.ok().unwrap_or_default();
    assert_eq!(
        payload_bytes.len(),
        ds64_fixed_payload_bytes() + 2 * ds64_table_entry_bytes()
    );

    let decoded = decode_ds64_payload(&payload_bytes);
    assert_eq!(decoded, Ok(payload.clone()));

    let chunk = encode_ds64_chunk(&payload);
    assert!(chunk.is_ok());
    let chunk_bytes = chunk.ok().unwrap_or_default();
    assert_eq!(decode_ds64_chunk(&chunk_bytes), Ok(payload.clone()));

    let fp1 = ds64_fingerprint_fnv1a64(&payload);
    let fp2 = ds64_fingerprint_fnv1a64(&payload);
    assert!(fp1.is_ok());
    assert_eq!(fp1, fp2);

    assert!(!can_downgrade_to_riff(&payload));
    let small = Ds64Payload {
        riff_size: 4096,
        data_size: 2048,
        sample_count: 512,
        table: vec![],
    };
    assert!(can_downgrade_to_riff(&small));
}

#[test]
fn ds64_validation_rejects_reserved_duplicate_and_mismatch() {
    let reserved = Ds64Payload {
        riff_size: 100,
        data_size: 64,
        sample_count: 16,
        table: vec![ChunkSizeEntry {
            chunk_id: data_id(),
            chunk_size: 64,
        }],
    };
    assert!(matches!(
        encode_ds64_payload(&reserved),
        Err(Rf64Error::ReservedTableChunkId { .. })
    ));

    let duplicate = Ds64Payload {
        riff_size: 100,
        data_size: 64,
        sample_count: 16,
        table: vec![
            ChunkSizeEntry {
                chunk_id: *b"bext",
                chunk_size: 100,
            },
            ChunkSizeEntry {
                chunk_id: *b"bext",
                chunk_size: 200,
            },
        ],
    };
    assert!(matches!(
        encode_ds64_payload(&duplicate),
        Err(Rf64Error::DuplicateTableChunkId { .. })
    ));

    assert!(validate_sample_count(1_250_000_000, 4, 5_000_000_000).is_ok());
    assert!(matches!(
        validate_sample_count(100, 4, 404),
        Err(Rf64Error::SampleCountMismatch { .. })
    ));
    assert!(matches!(
        validate_sample_count(100, 0, 0),
        Err(Rf64Error::InvalidBlockAlign)
    ));
}

#[test]
fn junk_placeholder_upgrades_in_place_and_keeps_remainder() {
    let short_err = encode_junk_placeholder_chunk(20);
    assert!(matches!(short_err, Err(Rf64Error::InvalidJunkSize { .. })));

    let junk_res = encode_junk_placeholder_chunk(64);
    assert!(junk_res.is_ok());
    let mut chunk = junk_res.ok().unwrap_or_default();
    let payload = Ds64Payload {
        riff_size: 6_000_000_000,
        data_size: 5_999_999_900,
        sample_count: 1_499_999_975,
        table: vec![],
    };

    let report_res = upgrade_junk_chunk_to_ds64(&mut chunk, &payload);
    assert!(report_res.is_ok());
    let report = report_res.ok();
    assert_eq!(
        report,
        Some(JunkUpgradeReport {
            original_payload_bytes: 64,
            target_payload_bytes: 28,
            leftover_junk_bytes: 36,
            replaced_in_place: true,
        })
    );
    assert_eq!(decode_ds64_chunk(&chunk), Ok(payload));
    assert_eq!(&chunk[36..40], &junk_id());
    assert_eq!(
        u32::from_le_bytes([chunk[40], chunk[41], chunk[42], chunk[43]]),
        28
    );
}

#[test]
fn container_header_sentinel_and_alignment_checks() {
    let riff_hdr = ContainerHeader {
        format: ContainerFormat::Riff,
        size_field: 1024,
        form_type: wave_id(),
    };
    let encoded_riff = encode_container_header(riff_hdr);
    assert!(encoded_riff.is_ok());
    let riff_bytes = encoded_riff.ok().unwrap_or([0u8; 12]);
    assert_eq!(decode_container_header(&riff_bytes), Ok(riff_hdr));

    let bad_riff = ContainerHeader {
        format: ContainerFormat::Riff,
        size_field: size_sentinel_u32(),
        form_type: wave_id(),
    };
    assert!(matches!(
        encode_container_header(bad_riff),
        Err(Rf64Error::UnexpectedSentinelInRiff { .. })
    ));

    let bad_rf64 = ContainerHeader {
        format: ContainerFormat::Rf64,
        size_field: 1234,
        form_type: wave_id(),
    };
    assert!(matches!(
        encode_container_header(bad_rf64),
        Err(Rf64Error::MissingSentinelInRf64 { .. })
    ));

    let odd_align = compute_chunk_alignment(13);
    assert_eq!(
        odd_align,
        Ok(ChunkAlignment {
            payload_size: 13,
            padding_bytes: 1,
            aligned_payload_size: 14,
            total_chunk_bytes: 22,
        })
    );
    assert!(validate_padding_byte(13, Some(0), 21).is_ok());
    assert!(matches!(
        validate_padding_byte(13, None, 21),
        Err(Rf64Error::MissingPaddingByte { offset: 21 })
    ));
    assert!(matches!(
        validate_padding_byte(13, Some(0xAA), 21),
        Err(Rf64Error::NonZeroPaddingByte {
            offset: 21,
            value: 0xAA
        })
    ));
}

#[test]
fn canonical_table_sorts_deterministically() {
    let entries = vec![
        ChunkSizeEntry {
            chunk_id: *b"list",
            chunk_size: 32,
        },
        ChunkSizeEntry {
            chunk_id: *b"bext",
            chunk_size: 602,
        },
    ];
    let sorted = canonicalize_table(&entries);
    assert_eq!(
        sorted,
        Ok(vec![
            ChunkSizeEntry {
                chunk_id: *b"bext",
                chunk_size: 602,
            },
            ChunkSizeEntry {
                chunk_id: *b"list",
                chunk_size: 32,
            },
        ])
    );
}

#[test]
fn diagnostics_detect_bad_rf64_order_riff_ds64_and_truncation() {
    let mut riff_with_ds64 = Vec::new();
    let hdr = encode_container_header(ContainerHeader {
        format: ContainerFormat::Riff,
        size_field: 100,
        form_type: wave_id(),
    })
    .ok()
    .unwrap_or([0u8; 12]);
    riff_with_ds64.extend_from_slice(&hdr);
    let ds64_bytes = encode_ds64_chunk(&Ds64Payload {
        riff_size: 100,
        data_size: 40,
        sample_count: 10,
        table: vec![],
    })
    .ok()
    .unwrap_or_default();
    riff_with_ds64.extend_from_slice(&ds64_bytes);

    let diags = diagnose_container_chunks(&riff_with_ds64)
        .ok()
        .unwrap_or_default();
    assert!(
        diags
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    );

    let mut rf64_wrong_order = Vec::new();
    let rf64_hdr = encode_container_header(ContainerHeader {
        format: ContainerFormat::Rf64,
        size_field: size_sentinel_u32(),
        form_type: wave_id(),
    })
    .ok()
    .unwrap_or([0u8; 12]);
    rf64_wrong_order.extend_from_slice(&rf64_hdr);
    rf64_wrong_order.extend_from_slice(&fmt_id());
    rf64_wrong_order.extend_from_slice(&0u32.to_le_bytes());
    rf64_wrong_order.extend_from_slice(&ds64_bytes);

    let diags2 = diagnose_container_chunks(&rf64_wrong_order)
        .ok()
        .unwrap_or_default();
    assert!(diags2.len() >= 2);
}

#[test]
fn chinese_error_messages_are_non_empty() {
    let err = Rf64Error::InvalidDs64PayloadLength { actual: 12 };
    assert!(err.message_zh().contains("ds64"));
    assert_eq!(err.to_string(), err.message_zh());
    assert!(ContainerFormat::Rf64.label_zh().contains("RF64"));
    assert!(DiagnosticSeverity::Error.label_zh().contains("错误"));
}
