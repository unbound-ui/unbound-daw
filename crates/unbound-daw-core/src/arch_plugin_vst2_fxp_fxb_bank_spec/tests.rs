use super::*;

#[test]
fn roundtrip_fxp_params_preset() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"UBDW");
    let params = [0.0f32, 0.25, 0.5, 0.75, 1.0];
    let bytes = encode_fxp_params(fx_id, 200, "Warm Pad", &params).map_err(|e| e.to_string())?;
    let mut policy = Vst2ValidationPolicy::default();
    policy.expected_fx_id = Some(fx_id);
    policy.require_unit_params = true;

    let (doc, report) = parse_vst2_document(&bytes, &policy).map_err(|e| e.to_string())?;
    assert_eq!(report.kind, Vst2FileKind::PresetParams);
    assert_eq!(report.fx_id, fx_id);
    assert_eq!(report.fx_version, 200);
    assert_eq!(report.item_count, 5);
    assert_eq!(report.chunk_payload_bytes, 0);
    assert_eq!(report.actual_total_bytes, bytes.len());
    assert!(report.warnings.is_empty());

    match doc {
        Vst2Document::Preset(preset) => {
            assert_eq!(preset.program_name, "Warm Pad");
            assert_eq!(preset.params, params);
            assert!(preset.chunk_bytes.is_empty());
        }
        Vst2Document::Bank(_) => return Err("期望预设文档".to_string()),
    }
    Ok(())
}

#[test]
fn roundtrip_fxp_chunk_preset() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"SNTH");
    let chunk = [1u8, 2, 3, 4, 0xAA, 0xBB, 0xCC, 0xDD];
    let bytes = encode_fxp_chunk(fx_id, 101, "Bass Lead", &chunk).map_err(|e| e.to_string())?;
    let policy = Vst2ValidationPolicy::default();

    let (doc, report) = parse_vst2_document(&bytes, &policy).map_err(|e| e.to_string())?;
    assert_eq!(report.kind, Vst2FileKind::PresetChunk);
    assert_eq!(report.chunk_payload_bytes, chunk.len());

    match doc {
        Vst2Document::Preset(preset) => {
            assert_eq!(preset.program_name, "Bass Lead");
            assert_eq!(preset.chunk_bytes, chunk);
            assert!(preset.params.is_empty());
        }
        Vst2Document::Bank(_) => return Err("期望预设分块文档".to_string()),
    }
    Ok(())
}

#[test]
fn roundtrip_fxb_chunk_bank() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"VERB");
    let chunk = b"VST2_BANK_BLOB_V1";
    let bytes = encode_fxb_chunk(fx_id, 305, 8, 3, chunk).map_err(|e| e.to_string())?;
    let policy = Vst2ValidationPolicy::default();

    let (doc, report) = parse_vst2_document(&bytes, &policy).map_err(|e| e.to_string())?;
    assert_eq!(report.kind, Vst2FileKind::BankChunk);
    assert_eq!(report.item_count, 8);
    assert_eq!(report.chunk_payload_bytes, chunk.len());

    match doc {
        Vst2Document::Bank(bank) => {
            assert_eq!(bank.current_program, 3);
            assert_eq!(bank.chunk_bytes, chunk);
            assert!(bank.programs.is_empty());
        }
        Vst2Document::Preset(_) => return Err("期望音色库分块文档".to_string()),
    }
    Ok(())
}

#[test]
fn roundtrip_fxb_programs_bank_with_mixed_presets() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"COMP");
    let p1_bytes = encode_fxp_params(fx_id, 1, "Punch", &[0.2, 0.8]).map_err(|e| e.to_string())?;
    let p2_bytes = encode_fxp_chunk(fx_id, 1, "Glue", &[9, 8, 7]).map_err(|e| e.to_string())?;
    let policy = Vst2ValidationPolicy::default();

    let (d1, _) = parse_vst2_document(&p1_bytes, &policy).map_err(|e| e.to_string())?;
    let (d2, _) = parse_vst2_document(&p2_bytes, &policy).map_err(|e| e.to_string())?;
    let p1 = match d1 {
        Vst2Document::Preset(p) => p,
        Vst2Document::Bank(_) => return Err("期望首个预设".to_string()),
    };
    let p2 = match d2 {
        Vst2Document::Preset(p) => p,
        Vst2Document::Bank(_) => return Err("期望第二个预设".to_string()),
    };

    let bank_bytes = encode_fxb_programs(fx_id, 1, 1, &[p1, p2]).map_err(|e| e.to_string())?;
    let (doc, report) = parse_vst2_document(&bank_bytes, &policy).map_err(|e| e.to_string())?;
    assert_eq!(report.kind, Vst2FileKind::BankPrograms);
    assert_eq!(report.item_count, 2);
    assert_eq!(report.nested_program_kinds.get("FxCk"), Some(&1));
    assert_eq!(report.nested_program_kinds.get("FPCh"), Some(&1));

    match doc {
        Vst2Document::Bank(bank) => {
            assert_eq!(bank.current_program, 1);
            assert_eq!(bank.programs.len(), 2);
            assert_eq!(bank.programs[0].program_name, "Punch");
            assert_eq!(bank.programs[1].program_name, "Glue");
        }
        Vst2Document::Preset(_) => return Err("期望音色库文档".to_string()),
    }
    Ok(())
}

#[test]
fn rejects_bad_magic_and_truncated_headers() -> Result<(), String> {
    let policy = Vst2ValidationPolicy::default();
    let short_err = parse_vst2_header(&[0u8; 10], &policy);
    assert_eq!(
        short_err,
        Err(Vst2ValidationError::PayloadTooShort {
            expected_min: 28,
            actual: 10,
        })
    );

    let mut bad_outer = [0u8; 28];
    bad_outer[..4].copy_from_slice(b"BAD!");
    assert_eq!(
        parse_vst2_header(&bad_outer, &policy),
        Err(Vst2ValidationError::InvalidChunkMagic { found: *b"BAD!" })
    );

    let mut bad_inner = [0u8; 28];
    bad_inner[..4].copy_from_slice(b"CcnK");
    bad_inner[8..12].copy_from_slice(b"XXXX");
    bad_inner[12..16].copy_from_slice(&1u32.to_be_bytes());
    assert_eq!(
        parse_vst2_header(&bad_inner, &policy),
        Err(Vst2ValidationError::InvalidFxMagic { found: *b"XXXX" })
    );
    Ok(())
}

#[test]
fn rejects_byte_size_mismatch_and_trailing_bytes() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"DELY");
    let mut bytes = encode_fxp_chunk(fx_id, 1, "Echo", &[1, 2, 3, 4]).map_err(|e| e.to_string())?;
    bytes.push(0xFF);
    let policy = Vst2ValidationPolicy::default();
    let err = parse_vst2_document(&bytes, &policy);
    assert!(matches!(
        err,
        Err(Vst2ValidationError::TrailingBytesRemaining { remaining: 1 })
    ));

    let mut relaxed = policy.clone();
    relaxed.require_exact_trailing_bytes = false;
    let (_, report) = parse_vst2_document(&bytes, &relaxed).map_err(|e| e.to_string())?;
    assert!(!report.warnings.is_empty());

    let mut bad_len =
        encode_fxp_chunk(fx_id, 1, "Echo", &[1, 2, 3, 4]).map_err(|e| e.to_string())?;
    bad_len[4..8].copy_from_slice(&999u32.to_be_bytes());
    let err_len = parse_vst2_document(&bad_len, &policy);
    assert!(matches!(
        err_len,
        Err(Vst2ValidationError::ByteSizeMismatch { .. })
    ));
    Ok(())
}

#[test]
fn rejects_chunk_oob_and_non_unit_or_non_finite_params() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"EQ01");
    let mut oob = encode_fxp_chunk(fx_id, 1, "Tilt", &[1, 2]).map_err(|e| e.to_string())?;
    oob[56..60].copy_from_slice(&100u32.to_be_bytes());
    let policy = Vst2ValidationPolicy::default();
    let err = parse_vst2_document(&oob, &policy);
    assert!(matches!(
        err,
        Err(Vst2ValidationError::ChunkLengthOutOfBounds { .. })
    ));

    let nan_err = encode_fxp_params(fx_id, 1, "Bad", &[f32::NAN]);
    assert_eq!(
        nan_err,
        Err(Vst2ValidationError::ParameterNotFinite { index: 0 })
    );

    let out_range = encode_fxp_params(fx_id, 1, "Wide", &[1.5]).map_err(|e| e.to_string())?;
    let mut unit_policy = Vst2ValidationPolicy::default();
    unit_policy.require_unit_params = true;
    assert_eq!(
        parse_vst2_document(&out_range, &unit_policy),
        Err(Vst2ValidationError::ParameterOutOfRange {
            index: 0,
            value: 1.5,
        })
    );
    Ok(())
}

#[test]
fn rejects_plugin_id_version_and_limit_violations() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"TEST");
    let other_id = u32::from_be_bytes(*b"OTHR");
    let bytes = encode_fxp_chunk(fx_id, 10, "Init", &[0u8; 16]).map_err(|e| e.to_string())?;

    let mut id_policy = Vst2ValidationPolicy::default();
    id_policy.expected_fx_id = Some(other_id);
    assert_eq!(
        parse_vst2_document(&bytes, &id_policy),
        Err(Vst2ValidationError::PluginIdMismatch {
            expected: other_id,
            actual: fx_id,
        })
    );

    let mut cap_policy = Vst2ValidationPolicy::default();
    cap_policy.max_chunk_bytes = 8;
    assert_eq!(
        parse_vst2_document(&bytes, &cap_policy),
        Err(Vst2ValidationError::ChunkSizeExceeded { max: 8, actual: 16 })
    );

    let mut ver_bytes = bytes.clone();
    ver_bytes[12..16].copy_from_slice(&99u32.to_be_bytes());
    let policy = Vst2ValidationPolicy::default();
    assert_eq!(
        parse_vst2_document(&ver_bytes, &policy),
        Err(Vst2ValidationError::UnsupportedFormatVersion { version: 99 })
    );
    Ok(())
}

#[test]
fn rejects_nested_bank_errors_and_invalid_program_index() -> Result<(), String> {
    let fx_id = u32::from_be_bytes(*b"BNK1");
    let bad_index = encode_fxb_chunk(fx_id, 1, 2, 2, &[1, 2]);
    assert_eq!(
        bad_index,
        Err(Vst2ValidationError::CurrentProgramOutOfRange {
            current: 2,
            num_programs: 2,
        })
    );

    let p1_bytes = encode_fxp_params(fx_id, 1, "A", &[0.5]).map_err(|e| e.to_string())?;
    let policy = Vst2ValidationPolicy::default();
    let (d1, _) = parse_vst2_document(&p1_bytes, &policy).map_err(|e| e.to_string())?;
    let p1 = match d1 {
        Vst2Document::Preset(p) => p,
        Vst2Document::Bank(_) => return Err("期望预设".to_string()),
    };
    let mut bank_bytes = encode_fxb_programs(fx_id, 1, 0, &[p1]).map_err(|e| e.to_string())?;
    bank_bytes[156..160].copy_from_slice(b"NOPE");
    let err = parse_vst2_document(&bank_bytes, &policy);
    assert!(matches!(
        err,
        Err(Vst2ValidationError::NestedPresetInvalid {
            program_index: 0,
            ..
        })
    ));
    assert_eq!(format_fourcc(fx_id), "BNK1");
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() -> Result<(), String> {
    let err = Vst2ValidationError::InvalidChunkMagic { found: *b"ABCD" };
    let msg = err.to_string();
    assert!(msg.contains("外层魔数无效"));
    assert!(msg.contains("CcnK"));

    let name_err = encode_fxp_params(
        u32::from_be_bytes(*b"NAME"),
        1,
        "1234567890123456789012345678",
        &[],
    );
    assert_eq!(
        name_err,
        Err(Vst2ValidationError::InvalidProgramName { byte_len: 28 })
    );
    Ok(())
}
