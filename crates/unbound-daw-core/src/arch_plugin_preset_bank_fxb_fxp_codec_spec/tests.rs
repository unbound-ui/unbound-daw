use super::*;
use std::collections::BTreeSet;

#[test]
fn fxp_params_roundtrip_and_sniff() -> Result<(), CodecError> {
    let policy = CodecPolicy::strict_default();
    let fx_id = FourCc::from_ascii_str("SYN1")?;
    let preset = FxpPreset::new_params(
        fx_id,
        102,
        "Warm Lead".to_string(),
        vec![0.0, 0.25, 0.5, 0.75, 1.0],
    )?;

    let encoded = encode_fxp(&preset, &policy)?;
    assert_eq!(encoded.len(), 56 + 5 * 4);
    assert_eq!(
        sniff_container_kind(&encoded)?,
        FormatContainerKind::PresetParams
    );

    let decoded = decode_fxp(&encoded, &policy)?;
    assert_eq!(decoded, preset);
    assert_eq!(decoded.fingerprint(), preset.fingerprint());
    assert!(format_preset_summary_zh(&decoded).contains("单预设参数数组"));
    Ok(())
}

#[test]
fn fxp_opaque_chunk_roundtrip() -> Result<(), CodecError> {
    let policy = CodecPolicy::strict_default();
    let fx_id = FourCc::from_ascii_str("CHKP")?;
    let chunk = vec![0xde, 0xad, 0xbe, 0xef, 0x01, 0x02, 0x03];
    let preset = FxpPreset::new_chunk(fx_id, 300, "Opaque".to_string(), 16, chunk)?;

    let encoded = encode_fxp(&preset, &policy)?;
    assert_eq!(encoded.len(), 56 + 4 + 7);
    assert_eq!(
        sniff_container_kind(&encoded)?,
        FormatContainerKind::PresetChunk
    );

    let decoded = decode_document(&encoded, &policy)?;
    assert_eq!(decoded, DecodedDocument::Preset(preset));
    Ok(())
}

#[test]
fn fxb_regular_and_chunk_roundtrip() -> Result<(), CodecError> {
    let policy = CodecPolicy::strict_default();
    let fx_id = FourCc::from_ascii_str("EQ4B")?;
    let p0 = FxpPreset::new_params(fx_id, 200, "Flat".to_string(), vec![0.5, 0.5, 0.5])?;
    let p1 = FxpPreset::new_params(fx_id, 200, "Bright".to_string(), vec![0.2, 0.5, 0.9])?;
    let mut bank = FxbBank::new_regular(fx_id, 200, 1, vec![p0, p1])?;
    bank.reserved[0] = 0x5a;

    let encoded = encode_fxb(&bank, &policy)?;
    assert_eq!(
        sniff_container_kind(&encoded)?,
        FormatContainerKind::BankParams
    );
    let decoded = decode_fxb(&encoded, &policy)?;
    assert_eq!(decoded, bank);
    assert_eq!(decoded.get_program(1)?.name, "Bright");
    assert!(format_bank_summary_zh(&decoded).contains("预设库参数数组"));

    let chunk_bank = FxbBank::new_chunk(fx_id, 200, 64, 3, vec![1, 2, 3, 4, 5, 6, 7, 8])?;
    let encoded_chunk = encode_fxb(&chunk_bank, &policy)?;
    assert_eq!(
        sniff_container_kind(&encoded_chunk)?,
        FormatContainerKind::BankChunk
    );
    let decoded_chunk = decode_fxb(&encoded_chunk, &policy)?;
    assert_eq!(decoded_chunk, chunk_bank);
    Ok(())
}

#[test]
fn strict_error_handling_and_zh_messages() -> Result<(), CodecError> {
    let strict = CodecPolicy::strict_default();
    let fx_id = FourCc::from_ascii_str("ERRT")?;

    let bad_short = decode_fxp(&[0u8; 10], &strict);
    assert!(matches!(bad_short, Err(CodecError::BufferTooShort { .. })));
    if let Err(err) = bad_short {
        assert!(err.message_zh().contains("二进制数据长度不足"));
    }

    let valid = FxpPreset::new_params(fx_id, 1, "Base".to_string(), vec![0.25, 0.75])?;
    let mut bytes = encode_fxp(&valid, &strict)?;
    bytes[0] = b'X';
    let bad_magic = decode_fxp(&bytes, &strict);
    assert!(matches!(
        bad_magic,
        Err(CodecError::InvalidChunkMagic { .. })
    ));

    let mut trailing = encode_fxp(&valid, &strict)?;
    trailing.push(0xff);
    assert!(matches!(
        decode_fxp(&trailing, &strict),
        Err(CodecError::TrailingBytesDetected { count: 1 })
    ));

    let lenient = CodecPolicy::legacy_lenient();
    let decoded_trailing = decode_fxp(&trailing, &lenient)?;
    assert_eq!(decoded_trailing, valid);

    let nan_preset = FxpPreset::new_params(fx_id, 1, "NaN".to_string(), vec![f32::NAN, 1.5])?;
    assert!(matches!(
        encode_fxp(&nan_preset, &strict),
        Err(CodecError::NonFiniteParameterValue { index: 0 })
    ));
    let sanitized_bytes = encode_fxp(&nan_preset, &lenient)?;
    let sanitized = decode_fxp(&sanitized_bytes, &strict)?;
    assert_eq!(sanitized.payload, FxpPayload::Parameters(vec![0.0, 1.0]));

    let mut mismatched_size = encode_fxp(&valid, &strict)?;
    mismatched_size[7] = mismatched_size[7].wrapping_add(1);
    assert!(matches!(
        decode_fxp(&mismatched_size, &strict),
        Err(CodecError::DeclaredByteSizeMismatch { .. })
    ));

    let empty_bank = FxbBank::new_regular(fx_id, 1, 0, Vec::new())?;
    assert!(matches!(
        encode_fxb(&empty_bank, &strict),
        Err(CodecError::BankEmpty)
    ));
    Ok(())
}

#[test]
fn compatibility_migration_and_diff() -> Result<(), CodecError> {
    let old_id = FourCc::from_ascii_str("OLD1")?;
    let new_id = FourCc::from_ascii_str("NEW2")?;
    let p_old = FxpPreset::new_params(old_id, 100, "Legacy".to_string(), vec![0.2, 0.8])?;

    let target = PluginTargetSpec::new(new_id, 200, 150, 4)?
        .with_parameter_name(0, "增益".to_string())
        .with_default_parameter(2, 3500)
        .with_default_parameter(3, 8000);

    let compat = evaluate_compatibility(&DecodedDocument::Preset(p_old.clone()), &target);
    assert!(!compat.is_compatible);
    assert!(!compat.fx_id_match);
    assert_eq!(compat.version_relation, VersionRelation::Incompatible);
    assert!(format_compatibility_report_zh(&compat).contains("不兼容"));

    let mut plan = MigrationPlan::new(true, 0.5)?;
    plan.add_rule(MigrationRule::identity(0, 1))?;
    plan.add_rule(MigrationRule {
        source_index: 1,
        target_index: 0,
        scale: 0.5,
        offset: 0.1,
        invert: true,
        clamp_unit: true,
    })?;

    let migrated = migrate_preset_parameters(&p_old, &target, &plan)?;
    assert_eq!(migrated.fx_id, new_id);
    assert_eq!(migrated.fx_version, 200);
    if let FxpPayload::Parameters(params) = &migrated.payload {
        assert_eq!(params.len(), 4);
        assert!((params[0] - 0.2).abs() < 1e-5);
        assert!((params[1] - 0.2).abs() < 1e-5);
        assert!((params[2] - 0.35).abs() < 1e-5);
        assert!((params[3] - 0.8).abs() < 1e-5);
    } else {
        return Err(CodecError::PayloadKindMismatch);
    }

    let bank_old = FxbBank::new_regular(old_id, 100, 0, vec![p_old])?;
    let migrated_bank = migrate_bank_parameters(&bank_old, &target, &plan)?;
    let diff = diff_banks(&bank_old, &migrated_bank, 1e-6)?;
    assert!(!diff.is_identical());
    assert!(diff.fx_id_changed);
    assert!(diff.fx_version_changed);
    assert!(diff.modified_slots.contains_key(&0));
    Ok(())
}

#[test]
fn library_index_manifest_and_tamper_detection() -> Result<(), CodecError> {
    let policy = CodecPolicy::strict_default();
    let fx_id = FourCc::from_ascii_str("LIB1")?;
    let p1 = FxpPreset::new_params(fx_id, 1, "Pad A".to_string(), vec![0.1, 0.9])?;
    let p2 = p1.clone();
    let len1 = encode_fxp(&p1, &policy)?.len();

    let mut index = PresetLibraryIndex::new();
    let mut tags = BTreeSet::new();
    tags.insert("pad".to_string());

    index.register_document(
        "preset-a".to_string(),
        "铺底音色甲".to_string(),
        "合成器".to_string(),
        &DecodedDocument::Preset(p1),
        len1,
        tags.clone(),
    )?;
    index.register_document(
        "preset-b".to_string(),
        "铺底音色乙".to_string(),
        "合成器".to_string(),
        &DecodedDocument::Preset(p2),
        len1,
        tags,
    )?;

    assert_eq!(index.len(), 2);
    assert_eq!(index.find_by_plugin_id(fx_id).len(), 2);
    assert_eq!(index.find_by_tag("pad").len(), 2);
    assert_eq!(index.find_duplicates().len(), 1);

    let manifest = index.export_manifest();
    let verified = PresetLibraryIndex::verify_manifest(&manifest)?;
    assert_eq!(verified, index);

    let tampered = manifest.replace("铺底音色甲", "铺底音色丙");
    assert!(matches!(
        PresetLibraryIndex::verify_manifest(&tampered),
        Err(CodecError::ChecksumMismatch { .. })
    ));

    let removed = index.remove("preset-b")?;
    assert_eq!(removed.entry_id, "preset-b");
    assert!(index.find_duplicates().is_empty());
    Ok(())
}
