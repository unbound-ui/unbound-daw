use super::*;

#[test]
fn fourcc_roundtrip_and_display() {
    let id = FourCc::from_bytes(*b"Syn1");
    assert_eq!(id.to_u32_be(), 0x5379_6E31);
    assert_eq!(FourCc::from_u32_be(0x5379_6E31), id);
    assert!(id.is_printable_ascii());
    assert_eq!(id.to_ascii_display(), "Syn1");
    assert_eq!(format!("{}", id), "Syn1(0x53796E31)");

    let binary = FourCc::from_bytes([0x01, b'A', 0x7F, b'Z']);
    assert!(!binary.is_printable_ascii());
    assert_eq!(binary.to_ascii_display(), ".A.Z");

    assert_eq!(FourCc::outer_chunk_magic(), FourCc(*b"CcnK"));
    assert_eq!(FourCc::fxp_param_magic(), FourCc(*b"FxCk"));
    assert_eq!(FourCc::fxp_chunk_magic(), FourCc(*b"FPCh"));
    assert_eq!(FourCc::fxb_param_magic(), FourCc(*b"FxBk"));
    assert_eq!(FourCc::fxb_chunk_magic(), FourCc(*b"FBCh"));
}

#[test]
fn preset_format_kind_classification() {
    assert_eq!(
        PresetFormatKind::from_fx_magic(FourCc(*b"FxCk")),
        Some(PresetFormatKind::FxpParameters)
    );
    assert_eq!(
        PresetFormatKind::from_fx_magic(FourCc(*b"FPCh")),
        Some(PresetFormatKind::FxpOpaqueChunk)
    );
    assert_eq!(
        PresetFormatKind::from_fx_magic(FourCc(*b"FxBk")),
        Some(PresetFormatKind::FxbParameters)
    );
    assert_eq!(
        PresetFormatKind::from_fx_magic(FourCc(*b"FBCh")),
        Some(PresetFormatKind::FxbOpaqueChunk)
    );
    assert_eq!(PresetFormatKind::from_fx_magic(FourCc(*b"NOPE")), None);

    assert!(!PresetFormatKind::FxpParameters.is_bank());
    assert!(!PresetFormatKind::FxpParameters.is_opaque_chunk());
    assert!(PresetFormatKind::FxpOpaqueChunk.is_opaque_chunk());
    assert!(PresetFormatKind::FxbParameters.is_bank());
    assert!(PresetFormatKind::FxbOpaqueChunk.is_bank());
    assert!(PresetFormatKind::FxbOpaqueChunk.is_opaque_chunk());
}

#[test]
fn fxp_parameters_encode_decode_roundtrip() -> Result<(), CodecError> {
    let limits = CodecLimits::default();
    let fx_id = FourCc(*b"UBSY");
    let prog = FxpProgram::from_parameters(fx_id, 1020, "Warm Pad", vec![0.0, 0.25, 0.5, 1.0])?;
    let wire = encode_fxp(&prog, &limits)?;
    assert_eq!(&wire[0..4], b"CcnK");
    assert_eq!(&wire[8..12], b"FxCk");
    assert_eq!(wire.len(), 56 + 16);

    let decoded = decode_fxp(&wire, &limits)?;
    assert_eq!(decoded, prog);
    assert_eq!(decoded.digest(), prog.digest());
    Ok(())
}

#[test]
fn fxp_opaque_chunk_encode_decode_roundtrip() -> Result<(), CodecError> {
    let limits = CodecLimits::default();
    let fx_id = FourCc(*b"UBFX");
    let payload = vec![0xDE, 0xAD, 0xBE, 0xEF, 0x10, 0x20, 0x30];
    let prog = FxpProgram::from_opaque_chunk(fx_id, 200, "Opaque Reverb", 12, payload.clone());
    let wire = encode_document(&PresetDocument::Program(prog.clone()), &limits)?;
    assert_eq!(&wire[8..12], b"FPCh");
    assert_eq!(wire.len(), 56 + 4 + payload.len());

    let doc = decode_document(&wire, &limits)?;
    assert_eq!(doc.kind(), PresetFormatKind::FxpOpaqueChunk);
    assert_eq!(doc.fx_id(), fx_id);
    assert_eq!(doc.fx_version(), 200);
    assert_eq!(doc.digest(), prog.digest());
    assert_eq!(doc, PresetDocument::Program(prog));
    Ok(())
}

#[test]
fn fxb_parameters_bank_roundtrip_and_catalog_index() -> Result<(), CodecError> {
    let limits = CodecLimits::strict();
    let fx_id = FourCc(*b"LEAD");
    let p0 = FxpProgram::from_parameters(fx_id, 300, "Init Lead", vec![0.1, 0.5, 0.9])?;
    let p1 = FxpProgram::from_parameters(fx_id, 300, "Acid Bass", vec![0.8, 0.2, 0.4])?;
    let p2 = FxpProgram::from_parameters(fx_id, 300, "Init Lead", vec![0.1, 0.5, 0.9])?;

    let bank = FxbBank::from_programs(fx_id, 300, 1, vec![p0.clone(), p1.clone(), p2])?;
    assert_eq!(bank.header.format_version, 2);
    assert_eq!(bank.current_program, 1);

    let wire = encode_fxb(&bank, &limits)?;
    assert_eq!(&wire[0..4], b"CcnK");
    assert_eq!(&wire[8..12], b"FxBk");

    let decoded = decode_fxb(&wire, &limits)?;
    assert_eq!(decoded, bank);
    assert_eq!(decoded.extract_program(0)?, p0);
    assert_eq!(decoded.extract_program(1)?, p1);
    assert_eq!(decoded.digest(), bank.digest());

    let index = BankCatalogIndex::build_from_bank(&decoded)?;
    assert_eq!(index.unique_program_count(), 2);
    assert_eq!(index.find_slots_by_name("init lead"), vec![0, 2]);
    assert_eq!(index.find_slots_by_name("ACID BASS"), vec![1]);
    let dup_groups = index.duplicate_digest_groups();
    assert_eq!(dup_groups.len(), 1);
    assert_eq!(dup_groups[0].1, vec![0, 2]);
    Ok(())
}

#[test]
fn fxb_opaque_chunk_bank_roundtrip() -> Result<(), CodecError> {
    let limits = CodecLimits::strict();
    let fx_id = FourCc(*b"DRUM");
    let raw_state = b"STATE-V2-BINARY-BLOB".to_vec();
    let bank = FxbBank::from_opaque_chunk(fx_id, 410, 16, 3, raw_state)?;
    let wire = encode_document(&PresetDocument::Bank(bank.clone()), &limits)?;
    assert_eq!(&wire[8..12], b"FBCh");

    let decoded = decode_fxb(&wire, &limits)?;
    assert_eq!(decoded, bank);
    assert!(decoded.extract_program(0).is_err());
    assert!(BankCatalogIndex::build_from_bank(&decoded).is_err());
    Ok(())
}

#[test]
fn error_cases_return_chinese_diagnostics() -> Result<(), CodecError> {
    let limits = CodecLimits::strict();

    let err_short = decode_document(&[0_u8; 10], &limits);
    assert!(matches!(err_short, Err(CodecError::InputTooShort { .. })));
    if let Err(e) = err_short {
        assert!(e.to_string().contains("输入字节流过短"));
    }

    let mut bad_magic = vec![0_u8; 56];
    bad_magic[0..4].copy_from_slice(b"BAD!");
    let err_magic = decode_document(&bad_magic, &limits);
    assert!(matches!(
        err_magic,
        Err(CodecError::InvalidOuterMagic { .. })
    ));
    if let Err(e) = err_magic {
        assert!(e.to_string().contains("外部块魔数无效"));
    }

    let fx_id = FourCc(*b"TEST");
    let prog = FxpProgram::from_parameters(fx_id, 1, "BadVal", vec![f32::NAN])?;
    let err_nan = encode_fxp(&prog, &limits);
    assert!(matches!(
        err_nan,
        Err(CodecError::NonFiniteParameter { param_index: 0 })
    ));
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("非有限浮点数"));
    }

    let prog_range = FxpProgram::from_parameters(fx_id, 1, "OutRange", vec![1.5])?;
    let err_range = encode_fxp(&prog_range, &limits);
    assert!(matches!(
        err_range,
        Err(CodecError::ParameterOutOfRange { param_index: 0, .. })
    ));
    let lenient = CodecLimits::lenient();
    let encoded_lenient = encode_fxp(&prog_range, &lenient)?;
    let decoded_lenient = decode_fxp(&encoded_lenient, &lenient)?;
    assert_eq!(decoded_lenient, prog_range);

    let long_name = "01234567890123456789012345678";
    let prog_long = FxpProgram::from_parameters(fx_id, 1, long_name, vec![0.5])?;
    assert!(matches!(
        encode_fxp(&prog_long, &limits),
        Err(CodecError::ProgramNameTooLong { .. })
    ));

    let prog_nul = FxpProgram::from_parameters(fx_id, 1, "A\0B", vec![0.5])?;
    assert!(matches!(
        encode_fxp(&prog_nul, &limits),
        Err(CodecError::ProgramNameContainsNul)
    ));

    Ok(())
}

#[test]
fn strict_byte_size_trailing_and_reserved_checks() -> Result<(), CodecError> {
    let strict = CodecLimits::strict();
    let lenient = CodecLimits::lenient();
    let fx_id = FourCc(*b"CHK1");
    let prog = FxpProgram::from_parameters(fx_id, 10, "Clean", vec![0.25, 0.75])?;
    let mut wire = encode_fxp(&prog, &strict)?;
    wire.push(0xAA);

    assert!(matches!(
        decode_fxp(&wire, &strict),
        Err(CodecError::ByteSizeMismatch { .. })
    ));
    let mut relaxed_size = strict;
    relaxed_size.strict_byte_size = false;
    assert!(matches!(
        decode_fxp(&wire, &relaxed_size),
        Err(CodecError::TrailingBytesDetected { .. })
    ));
    let ok_lenient = decode_fxp(&wire, &lenient)?;
    assert_eq!(ok_lenient, prog);

    let bank = FxbBank::from_programs(fx_id, 10, 0, vec![prog])?;
    let mut bank_wire = encode_fxb(&bank, &strict)?;
    bank_wire[40] = 0x7F;
    assert!(matches!(
        decode_fxb(&bank_wire, &strict),
        Err(CodecError::NonZeroReservedBytes { nonzero_count: 1 })
    ));
    let decoded_default = decode_fxb(&bank_wire, &CodecLimits::default())?;
    assert_eq!(decoded_default.reserved_nonzero_bytes, 1);
    Ok(())
}

#[test]
fn compatibility_reconciliation_and_diffing() -> Result<(), CodecError> {
    let limits = CodecLimits::default();
    let fx_id = FourCc(*b"COMP");
    let p_v1 = FxpProgram::from_parameters(fx_id, 100, "Punch", vec![0.2, 0.4, 0.6])?;
    let doc = PresetDocument::Program(p_v1.clone());

    let report_upgrade = assess_plugin_compatibility(&doc, fx_id, 200, 5);
    assert_eq!(report_upgrade.level, CompatibilityLevel::VersionUpgrade);
    assert_eq!(
        report_upgrade.param_action,
        ParamCountAction::PadWithDefaults { missing: 2 }
    );
    assert!(report_upgrade.summary.contains("向前兼容迁移"));

    let report_mismatch = assess_plugin_compatibility(&doc, FourCc(*b"OTHR"), 100, 2);
    assert_eq!(report_mismatch.level, CompatibilityLevel::PluginIdMismatch);
    assert_eq!(
        report_mismatch.param_action,
        ParamCountAction::Truncate { excess: 1 }
    );

    let padded = reconcile_program_parameters(&p_v1, 5, &[0.0, 0.0, 0.0, 0.75, 0.9], &limits)?;
    assert_eq!(padded.num_params, 5);
    if let FxpPayload::Parameters(vals) = &padded.payload {
        assert_eq!(vals, &vec![0.2, 0.4, 0.6, 0.75, 0.9]);
    } else {
        return Err(CodecError::InvalidDocumentConversion {
            detail: String::from("补齐结果应保持参数载荷类型"),
        });
    }

    let p_v2 = FxpProgram::from_parameters(fx_id, 100, "Punch Bright", vec![0.2, 0.45, 0.6])?;
    let p_diff = diff_programs(&p_v1, &p_v2, 0.001);
    assert!(!p_diff.is_empty());
    assert_eq!(
        p_diff.name_changed,
        Some((String::from("Punch"), String::from("Punch Bright")))
    );
    assert_eq!(p_diff.param_deltas.len(), 1);
    assert_eq!(p_diff.param_deltas[0].index, 1);

    let b1 = FxbBank::from_programs(fx_id, 100, 0, vec![p_v1.clone()])?;
    let b2 = FxbBank::from_programs(fx_id, 100, 1, vec![p_v2, p_v1])?;
    let b_diff = diff_banks(&b1, &b2, 0.001);
    assert!(!b_diff.is_empty());
    assert_eq!(b_diff.current_program_changed, Some((0, 1)));
    assert!(b_diff.added_slots.contains(&1));
    assert!(b_diff.modified_slots.contains_key(&0));
    Ok(())
}

#[test]
fn bank_mismatched_plugin_id_and_empty_rejected() -> Result<(), CodecError> {
    let fx_a = FourCc(*b"PLGA");
    let fx_b = FourCc(*b"PLGB");
    let p_a = FxpProgram::from_parameters(fx_a, 1, "A", vec![0.5])?;
    let p_b = FxpProgram::from_parameters(fx_b, 1, "B", vec![0.5])?;

    assert!(matches!(
        FxbBank::from_programs(fx_a, 1, 0, vec![]),
        Err(CodecError::EmptyBank)
    ));
    assert!(matches!(
        FxbBank::from_programs(fx_a, 1, 0, vec![p_a, p_b]),
        Err(CodecError::BankPluginIdMismatch {
            program_index: 1,
            ..
        })
    ));
    Ok(())
}
