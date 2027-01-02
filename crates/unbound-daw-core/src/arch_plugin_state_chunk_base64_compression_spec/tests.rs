use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "操作失败：{}", err);
            loop {}
        }
    }
}

fn assert_err_kind<T>(res: ChunkResult<T>, target: ChunkSpecErrorKind) {
    match res {
        Ok(_) => assert!(false, "预期返回错误 {:?}，实际成功", target),
        Err(err) => assert_eq!(err.kind(), target, "错误类型不匹配：{}", err),
    }
}

#[test]
fn test_crc32_known_vectors() {
    let sample = b"123456789";
    assert_eq!(
        compute_checksum(IntegrityAlgorithm::Crc32Ieee, sample),
        0xCBF4_3926
    );
    assert_eq!(
        compute_checksum(IntegrityAlgorithm::Crc32cCastagnoli, sample),
        0xE306_9283
    );

    let mut h = Crc32Hasher::new(IntegrityAlgorithm::Crc32Ieee);
    h.update(b"1234");
    h.update(b"56789");
    assert_eq!(h.finalize(), 0xCBF4_3926);

    let hex = format_checksum_hex(0xCBF4_3926);
    assert_eq!(hex, "cbf43926");
    assert_eq!(must_ok(parse_checksum_hex("0xCBF43926")), 0xCBF4_3926);
    assert_err_kind(
        parse_checksum_hex("1234"),
        ChunkSpecErrorKind::InvalidEnvelope,
    );
}

#[test]
fn test_version_and_format_labels() {
    for v in [
        ChunkSchemaVersion::V1,
        ChunkSchemaVersion::V2,
        ChunkSchemaVersion::V3,
    ] {
        assert_eq!(must_ok(ChunkSchemaVersion::from_code(v.code())), v);
        assert_eq!(must_ok(ChunkSchemaVersion::parse_label(v.label())), v);
    }
    assert_err_kind(
        ChunkSchemaVersion::from_code(99),
        ChunkSpecErrorKind::UnsupportedVersion,
    );

    for fmt_item in PluginBinaryFormat::all_formats() {
        assert_eq!(
            must_ok(PluginBinaryFormat::from_code(fmt_item.code())),
            fmt_item
        );
        assert_eq!(
            must_ok(PluginBinaryFormat::parse_label(fmt_item.label())),
            fmt_item
        );
    }
    assert_err_kind(
        PluginBinaryFormat::from_code(42),
        ChunkSpecErrorKind::UnknownFormatCode,
    );
    assert!(PluginBinaryFormat::Vst3.requires_metadata_bridge(PluginBinaryFormat::Au));
    assert!(!PluginBinaryFormat::Vst3.requires_metadata_bridge(PluginBinaryFormat::Vst3));
}

#[test]
fn test_chunk_flags_roundtrip() {
    let mut flags = ChunkFlags::empty();
    flags.set_preset_snapshot(true);
    flags.set_bypass_hint(true);
    flags.set_strict_canonical(true);
    let parsed = must_ok(ChunkFlags::from_bits(flags.bits()));
    assert_eq!(parsed, flags);
    assert!(parsed.preset_snapshot());
    assert!(parsed.bypass_hint());
    assert!(parsed.strict_canonical());
    assert!(!parsed.encrypted_hint());
    let labels = parsed.active_labels();
    assert!(labels.contains(&"preset_snapshot"));
    assert!(labels.contains(&"bypass_hint"));
    assert_err_kind(
        ChunkFlags::from_bits(1 << 15),
        ChunkSpecErrorKind::UnknownFlags,
    );
}

#[test]
fn test_rle_roundtrip_and_errors() {
    let empty: Vec<u8> = Vec::new();
    assert_eq!(
        must_ok(rle_decompress(&rle_compress(&empty), 0, 1024)),
        empty
    );

    let single = vec![0x7A];
    assert_eq!(
        must_ok(rle_decompress(&rle_compress(&single), 1, 1024)),
        single
    );

    let mut repeated = vec![0xAA; 500];
    repeated.extend_from_slice(&[1, 2, 3, 4, 5]);
    repeated.extend(std::iter::repeat(0x00).take(300));
    let comp = rle_compress(&repeated);
    assert!(comp.len() < repeated.len());
    assert_eq!(
        must_ok(rle_decompress(&comp, repeated.len(), 4096)),
        repeated
    );

    assert_err_kind(
        rle_decompress(&[0x80], 4, 1024),
        ChunkSpecErrorKind::CorruptRleStream,
    );
    assert_err_kind(
        rle_decompress(&[0x05, 1, 2], 6, 1024),
        ChunkSpecErrorKind::CorruptRleStream,
    );
    assert_err_kind(
        rle_decompress(&comp, repeated.len(), 100),
        ChunkSpecErrorKind::DecompressionLimitExceeded,
    );
    assert_err_kind(
        rle_decompress(&comp, repeated.len() + 10, 4096),
        ChunkSpecErrorKind::LengthMismatch,
    );
}

#[test]
fn test_lz77_roundtrip_and_overlap() {
    let empty: Vec<u8> = Vec::new();
    assert_eq!(
        must_ok(lz77_decompress(&lz77_compress(&empty), 0, 1024)),
        empty
    );

    let mut pattern = Vec::new();
    for _ in 0..40 {
        pattern.extend_from_slice(b"UnboundDAW-DSP-Preset-Chunk-");
    }
    let comp = lz77_compress(&pattern);
    assert!(comp.len() < pattern.len() / 2);
    assert_eq!(
        must_ok(lz77_decompress(&comp, pattern.len(), 8192)),
        pattern
    );

    let mut pseudo: Vec<u8> = Vec::with_capacity(600);
    let mut seed = 0x1234_5678u32;
    for _ in 0..600 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        pseudo.push((seed >> 24) as u8);
    }
    let pcomp = lz77_compress(&pseudo);
    assert_eq!(must_ok(lz77_decompress(&pcomp, pseudo.len(), 4096)), pseudo);

    assert_err_kind(
        lz77_decompress(&[0x80, 0x00], 8, 1024),
        ChunkSpecErrorKind::CorruptLzStream,
    );
    assert_err_kind(
        lz77_decompress(&[0x80, 0x00, 0x05], 8, 1024),
        ChunkSpecErrorKind::CorruptLzStream,
    );
}

#[test]
fn test_auto_compression_selection() {
    let policy = SpecPolicy::default();
    let repeated = vec![0x55; 1024];
    let (algo, data, stats) = compress_payload(CompressionAlgorithm::Auto, &repeated);
    assert!(matches!(
        algo,
        CompressionAlgorithm::Rle | CompressionAlgorithm::Lz77Lite
    ));
    assert!(stats.compressed_len < stats.raw_len);
    assert!(stats.saved_bytes() > 0);
    assert!(stats.ratio_permille() < 500);
    assert_eq!(
        must_ok(decompress_payload(algo, &data, repeated.len(), &policy)),
        repeated
    );

    let small = vec![1, 2, 3, 4];
    let (s_algo, s_data, _) = compress_payload(CompressionAlgorithm::Auto, &small);
    assert_eq!(s_algo, CompressionAlgorithm::None);
    assert_eq!(s_data, small);
}

#[test]
fn test_base64_variants_and_strict_padding() {
    let samples: [&[u8]; 6] = [b"", b"f", b"fo", b"foo", b"foob", b"fooba"];
    for variant in [
        Base64Variant::Standard,
        Base64Variant::StandardNoPad,
        Base64Variant::UrlSafe,
        Base64Variant::UrlSafeNoPad,
    ] {
        for sample in samples {
            let encoded = base64_encode(sample, variant);
            let decoded = must_ok(base64_decode(&encoded, variant, true));
            assert_eq!(decoded.as_slice(), sample);
        }
    }

    let payload = b"plugin-state-binary-sample-\xFB\xFF\xFE\x00\x3E\x3F";
    let wrapped = base64_encode_wrapped(payload, Base64Variant::Standard, 12);
    assert!(wrapped.contains('\n'));
    assert_eq!(
        must_ok(base64_decode(&wrapped, Base64Variant::Standard, true)),
        payload
    );

    assert_err_kind(
        base64_decode("abc", Base64Variant::Standard, true),
        ChunkSpecErrorKind::InvalidBase64Length,
    );
    assert_err_kind(
        base64_decode("a===", Base64Variant::Standard, true),
        ChunkSpecErrorKind::InvalidBase64Padding,
    );
    assert_err_kind(
        base64_decode("ab$=", Base64Variant::Standard, true),
        ChunkSpecErrorKind::InvalidBase64Char,
    );
    assert_err_kind(
        base64_decode("AB==", Base64Variant::Standard, true),
        ChunkSpecErrorKind::InvalidBase64Padding,
    );
}

#[test]
fn test_metadata_canonical_encode_decode() {
    let policy = SpecPolicy::default();
    let mut meta = PluginChunkMetadata::new();
    must_ok(meta.insert("zeta", "last", &policy));
    must_ok(meta.insert("alpha", "first", &policy));
    must_ok(meta.insert("preset.name", "Warm Pad", &policy));

    let encoded = must_ok(meta.encode_canonical(&policy));
    let decoded = must_ok(PluginChunkMetadata::decode_canonical(&encoded, &policy));
    assert_eq!(decoded, meta);
    assert_eq!(decoded.get("preset.name"), Some("Warm Pad"));

    assert_err_kind(
        meta.insert("", "x", &policy),
        ChunkSpecErrorKind::InvalidMetadata,
    );
    assert_err_kind(
        meta.insert("bad key", "x", &policy),
        ChunkSpecErrorKind::InvalidMetadata,
    );
    assert_err_kind(
        meta.insert("ok_key", "a\0b", &policy),
        ChunkSpecErrorKind::InvalidMetadata,
    );
}

#[test]
fn test_binary_frame_versions_v1_v2_v3() {
    let policy = SpecPolicy::default();
    let raw = vec![0x42; 512];

    for ver in [
        ChunkSchemaVersion::V1,
        ChunkSchemaVersion::V2,
        ChunkSchemaVersion::V3,
    ] {
        let mut frame =
            PluginStateChunkFrame::new(PluginBinaryFormat::Vst3, "org.unbound.eq8", raw.clone());
        frame.version = ver;
        frame.revision = 7;
        frame.timestamp_secs = 1_700_000_000;
        if ver.supports_metadata() {
            must_ok(frame.metadata.insert("author", "tester", &policy));
        }
        let (encoded, _) = must_ok(frame.encode_binary(&policy));
        let (decoded, _) = must_ok(PluginStateChunkFrame::decode_binary(
            &encoded,
            "org.unbound.eq8",
            &policy,
        ));
        assert_eq!(decoded.version, ver);
        assert_eq!(decoded.format, PluginBinaryFormat::Vst3);
        assert_eq!(decoded.raw_state, raw);
        if ver.supports_metadata() {
            assert_eq!(decoded.metadata.get("author"), Some("tester"));
            assert_eq!(decoded.revision, 7);
            assert_eq!(decoded.timestamp_secs, 1_700_000_000);
        }
    }
}

#[test]
fn test_binary_frame_tamper_detection() {
    let policy = SpecPolicy::default();
    let mut frame = PluginStateChunkFrame::new(
        PluginBinaryFormat::Clap,
        "org.unbound.comp",
        b"compressor-state-data-compressor-state-data-compressor-state-data".to_vec(),
    );
    must_ok(frame.metadata.insert("bank", "factory", &policy));
    let (mut encoded, _) = must_ok(frame.encode_binary(&policy));

    encoded[0] ^= 0x01;
    assert_err_kind(
        PluginStateChunkFrame::decode_binary(&encoded, "org.unbound.comp", &policy),
        ChunkSpecErrorKind::InvalidMagic,
    );
    encoded[0] ^= 0x01;

    let last = encoded.len() - 1;
    encoded[last] ^= 0xFF;
    assert_err_kind(
        PluginStateChunkFrame::decode_binary(&encoded, "org.unbound.comp", &policy),
        ChunkSpecErrorKind::TotalFrameChecksumMismatch,
    );
    encoded[last] ^= 0xFF;

    encoded.push(0x99);
    assert_err_kind(
        PluginStateChunkFrame::decode_binary(&encoded, "org.unbound.comp", &policy),
        ChunkSpecErrorKind::TrailingBytes,
    );
}

#[test]
fn test_envelope_armored_text_roundtrip() {
    let policy = SpecPolicy::default();
    let mut frame = PluginStateChunkFrame::new(
        PluginBinaryFormat::Au,
        "org.unbound.reverb",
        b"hall-reverb-impulse-state-hall-reverb-impulse-state-1234567890".to_vec(),
    );
    must_ok(frame.metadata.insert("room", "large_hall", &policy));

    let env = must_ok(frame.encode_envelope(&policy));
    let text = env.to_armored_text();
    let parsed = must_ok(Base64Envelope::parse_armored_text(&text));
    let (decoded, _) = must_ok(PluginStateChunkFrame::decode_envelope(&parsed, &policy));
    assert_eq!(decoded.raw_state, frame.raw_state);
    assert_eq!(decoded.plugin_id, frame.plugin_id);
    assert_eq!(decoded.metadata.get("room"), Some("large_hall"));

    assert_err_kind(
        Base64Envelope::parse_armored_text("not an envelope"),
        ChunkSpecErrorKind::InvalidEnvelope,
    );
}

#[test]
fn test_cross_format_migration_and_downgrade_guard() {
    let mut policy = SpecPolicy::default();
    let migrator = ChunkMigrator::new();

    let mut legacy = PluginStateChunkFrame::new(
        PluginBinaryFormat::LegacyRaw,
        "org.unbound.synth",
        b"legacy-synth-patch-legacy-synth-patch-legacy-synth-patch".to_vec(),
    );
    legacy.version = ChunkSchemaVersion::V1;

    let (upgraded, report) = must_ok(migrator.migrate_frame(
        &legacy,
        ChunkSchemaVersion::V3,
        PluginBinaryFormat::Vst3,
        &policy,
    ));
    assert_eq!(upgraded.version, ChunkSchemaVersion::V3);
    assert_eq!(upgraded.format, PluginBinaryFormat::Vst3);
    assert_eq!(report.source_checksum, report.target_checksum);
    assert_eq!(upgraded.metadata.get("migrated.from_version"), Some("v1"));
    assert_eq!(
        upgraded.metadata.get("migrated.from_format"),
        Some("legacy_raw")
    );
    assert!(upgraded.flags.has_migration_trail());

    let (bridged, bridge_report) = must_ok(migrator.migrate_frame(
        &upgraded,
        ChunkSchemaVersion::V3,
        PluginBinaryFormat::Au,
        &policy,
    ));
    assert!(bridge_report.plan.requires_bridge);
    assert_eq!(
        bridged.metadata.get("migrated.bridge"),
        Some("canonical_envelope")
    );

    assert_err_kind(
        migrator.plan_migration(
            &bridged,
            ChunkSchemaVersion::V1,
            PluginBinaryFormat::Au,
            &policy,
        ),
        ChunkSpecErrorKind::DowngradeRejected,
    );

    policy.allow_lossy_downgrade = true;
    let (downgraded, d_report) = must_ok(migrator.migrate_frame(
        &bridged,
        ChunkSchemaVersion::V1,
        PluginBinaryFormat::Au,
        &policy,
    ));
    assert!(d_report.plan.is_downgrade);
    assert!(downgraded.metadata.is_empty());

    assert_err_kind(
        migrator.plan_migration(
            &bridged,
            ChunkSchemaVersion::V3,
            PluginBinaryFormat::LegacyRaw,
            &policy,
        ),
        ChunkSpecErrorKind::IncompatibleMigration,
    );
}

#[test]
fn test_registry_audit_and_duplicates() {
    let policy = SpecPolicy::default();
    let mut registry = ChunkSpecRegistry::new();

    let f1 = PluginStateChunkFrame::new(PluginBinaryFormat::Vst3, "org.unbound.a", vec![0x11; 256]);
    let f2 = PluginStateChunkFrame::new(PluginBinaryFormat::Clap, "org.unbound.b", vec![0x11; 256]);
    let f3 = PluginStateChunkFrame::new(PluginBinaryFormat::Lv2, "org.unbound.c", vec![0x22; 128]);

    must_ok(registry.insert_frame(f1.clone(), &policy));
    assert_err_kind(
        registry.insert_frame(f1, &policy),
        ChunkSpecErrorKind::DuplicateEntry,
    );
    must_ok(registry.insert_frame(f2, &policy));
    must_ok(registry.insert_frame(f3, &policy));

    assert_eq!(registry.len(), 3);
    assert_eq!(
        registry.plugin_ids(),
        vec![
            "org.unbound.a".to_string(),
            "org.unbound.b".to_string(),
            "org.unbound.c".to_string()
        ]
    );

    let report = must_ok(registry.audit_all(&policy));
    assert_eq!(report.total_chunks, 3);
    assert_eq!(report.unique_checksums, 2);
    assert_eq!(report.duplicate_checksums.len(), 1);
    assert_eq!(report.total_raw_bytes, 640);
    assert!(report.total_frame_bytes < report.total_raw_bytes);

    let entries = must_ok(registry.export_entries(&policy));
    assert_eq!(entries.len(), 3);

    must_ok(registry.remove("org.unbound.b"));
    assert_err_kind(
        registry.remove("org.unbound.missing"),
        ChunkSpecErrorKind::EntryNotFound,
    );
}

#[test]
fn test_policy_validation_and_expansion_ratio() {
    let mut policy = SpecPolicy::default();
    policy.max_raw_bytes = 64;
    policy.max_expansion_ratio = 4;
    policy.allowed_formats.remove(&PluginBinaryFormat::Lv2);

    assert_err_kind(
        policy.ensure_format_allowed(PluginBinaryFormat::Lv2),
        ChunkSpecErrorKind::PolicyViolation,
    );
    assert_err_kind(
        policy.check_raw_limit(128),
        ChunkSpecErrorKind::DecompressionLimitExceeded,
    );
    assert_err_kind(
        policy.check_expansion_ratio(100, 10),
        ChunkSpecErrorKind::DecompressionLimitExceeded,
    );
    assert_err_kind(
        policy.validate_plugin_id(""),
        ChunkSpecErrorKind::InvalidPluginId,
    );
    assert_err_kind(
        policy.validate_plugin_id("bad\nid"),
        ChunkSpecErrorKind::InvalidPluginId,
    );
}
