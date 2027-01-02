use super::*;

fn sample_component() -> AupresetComponentId {
    AupresetComponentId::from_fourcc_bytes(*b"aufx", *b"dely", *b"UNBD")
}

fn sample_document() -> AupresetDocument {
    let mut parameters = BTreeMap::new();
    parameters.insert(String::from("mix"), 0.42);
    parameters.insert(String::from("feedback"), 0.65);

    let mut custom_chunks = BTreeMap::new();
    let chunk = AupresetCustomChunk::new(
        String::from("vendor-state"),
        b"UNBD\x01\x02\x03\x04".to_vec(),
        Some(String::from("au-v2-blob")),
    );
    custom_chunks.insert(chunk.key.clone(), chunk);

    let mut extra_keys = BTreeMap::new();
    extra_keys.insert(
        String::from("author"),
        AupresetValue::String(String::from("测试作者")),
    );

    AupresetDocument {
        version: 2,
        component: sample_component(),
        name: String::from("大厅延迟 <暖色> & \"明亮\""),
        data: vec![0xde, 0xad, 0xbe, 0xef],
        render_quality: Some(96),
        element_name: Some(String::from("主输出")),
        parameters,
        custom_chunks,
        extra_keys,
    }
}

#[test]
fn base64_roundtrip_and_validation() -> Result<(), String> {
    let samples: [&[u8]; 5] = [b"", b"f", b"fo", b"foo", b"AUv2\x00\xff\x7fpreset"];
    for sample in samples {
        let encoded = encode_base64(sample);
        let decoded = decode_base64(&encoded).map_err(|e| e.to_string())?;
        assert_eq!(decoded.as_slice(), sample);
    }
    let with_ws = decode_base64("  QV\nUv\r\n  ").map_err(|e| e.to_string())?;
    assert_eq!(with_ws, b"AU/");

    assert!(decode_base64("abc").is_err());
    assert!(decode_base64("ab=c").is_err());
    assert!(decode_base64("ab!d").is_err());
    Ok(())
}

#[test]
fn aupreset_xml_roundtrip_preserves_all_fields() -> Result<(), String> {
    let doc = sample_document();
    let chunk_policy = CustomChunkPolicy::default();
    let migration_policy = AupresetMigrationPolicy::default();

    let xml = encode_aupreset_xml(&doc, &chunk_policy).map_err(|e| e.to_string())?;
    let report = decode_migrate_and_validate_aupreset(&xml, &migration_policy, &chunk_policy)
        .map_err(|e| e.to_string())?;

    assert!(report.steps.is_empty());
    assert!(report.warnings.is_empty());
    assert_eq!(report.document, doc);
    Ok(())
}

#[test]
fn migrate_v0_through_v2_normalizes_legacy_fields() -> Result<(), String> {
    let mut extra_keys = BTreeMap::new();
    extra_keys.insert(
        String::from("preset-name"),
        AupresetValue::String(String::from("旧版合唱预设")),
    );
    let mut legacy_params = BTreeMap::new();
    legacy_params.insert(
        String::from("rate"),
        AupresetValue::String(String::from("1.25")),
    );
    legacy_params.insert(String::from("depth"), AupresetValue::Integer(50));
    extra_keys.insert(
        String::from("legacy-params"),
        AupresetValue::Dict(legacy_params),
    );

    let doc = AupresetDocument {
        version: 0,
        component: sample_component(),
        name: String::new(),
        data: Vec::new(),
        render_quality: Some(255),
        element_name: None,
        parameters: BTreeMap::new(),
        custom_chunks: BTreeMap::new(),
        extra_keys,
    };

    let report =
        migrate_aupreset(doc, &AupresetMigrationPolicy::default()).map_err(|e| e.to_string())?;

    assert_eq!(report.document.version, 2);
    assert_eq!(report.document.name, "旧版合唱预设");
    assert_eq!(report.document.render_quality, Some(127));
    assert_eq!(report.document.parameters.get("rate"), Some(&1.25));
    assert_eq!(report.document.parameters.get("depth"), Some(&50.0));
    assert_eq!(report.steps.len(), 2);
    assert_eq!(report.steps[0].from_version, 0);
    assert_eq!(report.steps[1].to_version, 2);
    Ok(())
}

#[test]
fn future_version_policy_behaviors() -> Result<(), String> {
    let mut doc = sample_document();
    doc.version = 5;

    let reject_policy = AupresetMigrationPolicy {
        target_version: 2,
        future_policy: FutureVersionPolicy::Reject,
        ..AupresetMigrationPolicy::default()
    };
    let err = migrate_aupreset(doc.clone(), &reject_policy).err();
    assert!(matches!(
        err,
        Some(AupresetError::UnsupportedFutureVersion { actual: 5, max: 2 })
    ));

    let warn_policy = AupresetMigrationPolicy {
        target_version: 2,
        future_policy: FutureVersionPolicy::AllowWithWarning,
        ..AupresetMigrationPolicy::default()
    };
    let warn_report = migrate_aupreset(doc.clone(), &warn_policy).map_err(|e| e.to_string())?;
    assert_eq!(warn_report.document.version, 5);
    assert_eq!(warn_report.warnings.len(), 1);

    let clamp_policy = AupresetMigrationPolicy {
        target_version: 2,
        future_policy: FutureVersionPolicy::ClampToTarget,
        ..AupresetMigrationPolicy::default()
    };
    let clamp_report = migrate_aupreset(doc, &clamp_policy).map_err(|e| e.to_string())?;
    assert_eq!(clamp_report.document.version, 2);
    assert_eq!(clamp_report.steps.len(), 1);
    Ok(())
}

#[test]
fn custom_chunk_policy_enforces_magic_allowlist_and_crc() -> Result<(), String> {
    let mut doc = sample_document();
    let mut allowed = BTreeSet::new();
    allowed.insert(String::from("vendor-state"));
    let mut required_magic = BTreeMap::new();
    required_magic.insert(String::from("vendor-state"), b"UNBD".to_vec());

    let policy = CustomChunkPolicy {
        max_chunk_bytes: 32,
        max_total_bytes: 64,
        max_chunk_count: 2,
        allowed_keys: Some(allowed),
        required_magic,
        verify_checksums: true,
    };

    validate_aupreset_document(&doc, &policy).map_err(|e| e.to_string())?;

    if let Some(chunk) = doc.custom_chunks.get_mut("vendor-state") {
        chunk.crc32 ^= 0x0000_0001;
    }
    let crc_err = validate_aupreset_document(&doc, &policy).err();
    assert!(matches!(
        crc_err,
        Some(AupresetError::ChunkChecksumMismatch { .. })
    ));

    if let Some(chunk) = doc.custom_chunks.get_mut("vendor-state") {
        chunk.payload = b"BAD!1234".to_vec();
        chunk.crc32 = compute_crc32(&chunk.payload);
    }
    let magic_err = validate_aupreset_document(&doc, &policy).err();
    assert!(matches!(
        magic_err,
        Some(AupresetError::InvalidChunkMagic { .. })
    ));

    let extra = AupresetCustomChunk::new(String::from("unknown"), vec![1, 2, 3], None);
    doc.custom_chunks.insert(extra.key.clone(), extra);
    let allow_err = validate_aupreset_document(&doc, &policy).err();
    assert!(matches!(
        allow_err,
        Some(AupresetError::DisallowedChunkKey(_))
    ));
    Ok(())
}

#[test]
fn rejects_duplicate_keys_invalid_fourcc_and_bad_nesting() {
    let dup_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>name</key><string>a</string>
  <key>name</key><string>b</string>
</dict>
</plist>"#;
    let dup_err = decode_plist_xml(dup_xml).err();
    assert!(matches!(dup_err, Some(AupresetError::DuplicateKey(_))));

    let bad_component = AupresetComponentId {
        au_type: 0,
        subtype: u32::from_be_bytes(*b"dely"),
        manufacturer: u32::from_be_bytes(*b"UNBD"),
    };
    assert!(matches!(
        bad_component.validate(),
        Err(AupresetError::InvalidFourCc { .. })
    ));

    let mut deep = String::from("<plist version=\"1.0\">");
    let mut i = 0;
    while i < 40 {
        deep.push_str("<array>");
        i += 1;
    }
    let mut j = 0;
    while j < 40 {
        deep.push_str("</array>");
        j += 1;
    }
    deep.push_str("</plist>");
    assert!(matches!(
        decode_plist_xml(&deep),
        Err(AupresetError::NestingTooDeep { .. })
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        AupresetError::InputTooLarge { actual: 10, max: 5 },
        AupresetError::DuplicateKey(String::from("k")),
        AupresetError::InvalidRenderQuality(200),
        AupresetError::UnsupportedFutureVersion { actual: 9, max: 2 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
