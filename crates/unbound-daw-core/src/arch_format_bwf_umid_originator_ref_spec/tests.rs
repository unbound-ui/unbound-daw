use super::{
    BwfIdentityLedger, BwfIdentityRecord, BwfIssueCode, BwfIssueSeverity, BwfValidationPolicy,
    UmidForm, UmidMaterialType, UmidUniversalLabel, build_ebu_r99_originator_ref,
    classify_umid_slice, extract_bext_umid_and_originator_ref, parse_ebu_r99_originator_ref,
    parse_umid_bytes, parse_umid_hex, validate_bwf_identity_record,
};

fn make_basic_umid_slot(
    version: u8,
    material_type: UmidMaterialType,
    instance_number: u32,
    material_seed: u8,
) -> [u8; 64] {
    let label = UmidUniversalLabel::new(version, material_type, 0x11);
    let mut slot = [0u8; 64];
    slot[0..12].copy_from_slice(&label.bytes);
    slot[12] = 0x13;
    let inst = instance_number.to_be_bytes();
    slot[13..16].copy_from_slice(&inst[1..4]);
    for byte in &mut slot[16..32] {
        *byte = material_seed;
    }
    slot
}

fn make_extended_umid_slot(instance_number: u32, material_seed: u8, pack_seed: u8) -> [u8; 64] {
    let mut slot = make_basic_umid_slot(
        0x05,
        UmidMaterialType::Audio,
        instance_number,
        material_seed,
    );
    slot[12] = 0x33;
    for byte in &mut slot[32..64] {
        *byte = pack_seed;
    }
    slot
}

fn sample_originator_ref(serial_last: char) -> [u8; 32] {
    let serial = format!("00000000000{}", serial_last);
    match build_ebu_r99_originator_ref("CN", "UBD", &serial, "143025", "123456789") {
        Ok(value) => value,
        Err(err) => {
            assert!(err.is_empty(), "意外失败: {}", err);
            [0u8; 32]
        }
    }
}

#[test]
fn valid_basic_zero_padded_umid_and_r99_passes_strict() {
    let record = BwfIdentityRecord {
        asset_id: "clip_01".to_string(),
        bext_version: 2,
        umid_slot: make_basic_umid_slot(0x05, UmidMaterialType::Audio, 1, 0x42),
        originator_reference: sample_originator_ref('1'),
    };
    let report = validate_bwf_identity_record(&record, BwfValidationPolicy::broadcast_strict());
    assert!(report.is_valid());
    assert_eq!(report.error_count(), 0);
    assert_eq!(report.umid_form, UmidForm::BasicZeroPadded64);
    assert!(report.parsed_originator_ref.is_some());
}

#[test]
fn valid_extended_umid_passes_extended_required_policy() {
    let mut policy = BwfValidationPolicy::broadcast_strict();
    policy.require_extended_umid = true;
    let record = BwfIdentityRecord {
        asset_id: "clip_ext".to_string(),
        bext_version: 1,
        umid_slot: make_extended_umid_slot(7, 0x5A, 0x31),
        originator_reference: sample_originator_ref('2'),
    };
    let report = validate_bwf_identity_record(&record, policy);
    assert!(report.is_valid());
    assert_eq!(report.umid_form, UmidForm::Extended64);
    let parsed = report.parsed_umid;
    assert!(parsed.is_some());
    if let Some(umid) = parsed {
        assert_eq!(umid.instance_number, 7);
        assert_eq!(umid.canonical_hex().len(), 128);
    }
}

#[test]
fn invalid_umid_hex_and_slice_lengths_are_rejected() {
    let bad_len = parse_umid_hex("060A2B34");
    assert!(bad_len.is_err());
    if let Err(msg) = bad_len {
        assert!(msg.contains("64 或 128"));
    }

    let bad_char = parse_umid_hex(&"ZZ".repeat(32));
    assert!(bad_char.is_err());

    assert_eq!(classify_umid_slice(&[0u8; 16]), UmidForm::Malformed);
    assert!(parse_umid_bytes(&[1u8; 10]).is_err());
}

#[test]
fn legacy_ul_version_and_non_audio_type_enforced_by_strict_policy() {
    let record = BwfIdentityRecord {
        asset_id: "clip_legacy".to_string(),
        bext_version: 1,
        umid_slot: make_basic_umid_slot(0x01, UmidMaterialType::Picture, 0, 0x12),
        originator_reference: sample_originator_ref('3'),
    };
    let strict_report =
        validate_bwf_identity_record(&record, BwfValidationPolicy::broadcast_strict());
    assert!(!strict_report.is_valid());
    assert!(
        strict_report
            .issues
            .iter()
            .any(|i| i.code == BwfIssueCode::UmidLegacyVersionUsed)
    );
    assert!(
        strict_report
            .issues
            .iter()
            .any(|i| i.code == BwfIssueCode::UmidNonAudioMaterialType)
    );

    let compat_report =
        validate_bwf_identity_record(&record, BwfValidationPolicy::studio_compatible());
    assert!(compat_report.is_valid());
}

#[test]
fn absent_and_zero_material_umid_behave_per_policy() {
    let absent_record = BwfIdentityRecord {
        asset_id: "clip_absent".to_string(),
        bext_version: 1,
        umid_slot: [0u8; 64],
        originator_reference: sample_originator_ref('4'),
    };
    let strict =
        validate_bwf_identity_record(&absent_record, BwfValidationPolicy::broadcast_strict());
    assert!(!strict.is_valid());
    assert!(
        strict
            .issues
            .iter()
            .any(|i| i.code == BwfIssueCode::UmidAbsentNotAllowed)
    );

    let compat =
        validate_bwf_identity_record(&absent_record, BwfValidationPolicy::studio_compatible());
    assert!(compat.is_valid());

    let zero_mat = BwfIdentityRecord {
        asset_id: "clip_zero_mat".to_string(),
        bext_version: 1,
        umid_slot: make_basic_umid_slot(0x05, UmidMaterialType::Audio, 1, 0x00),
        originator_reference: sample_originator_ref('5'),
    };
    let zero_report =
        validate_bwf_identity_record(&zero_mat, BwfValidationPolicy::broadcast_strict());
    assert!(
        zero_report
            .issues
            .iter()
            .any(|i| i.code == BwfIssueCode::UmidZeroMaterialNumber)
    );
}

#[test]
fn originator_reference_ebu_r99_validation_cases() {
    let slot = sample_originator_ref('9');
    let parsed = parse_ebu_r99_originator_ref(&slot, true);
    assert!(parsed.is_ok());
    if let Ok(model) = parsed {
        assert_eq!(model.country_code, "CN");
        assert_eq!(model.organisation_code, "UBD");
        assert_eq!(model.origination_time, "143025");
        assert_eq!(model.random_number, "123456789");
    }

    assert!(
        build_ebu_r99_originator_ref("cn", "UBD", "000000000001", "120000", "000000001").is_err()
    );
    assert!(
        build_ebu_r99_originator_ref("CN", "UBD", "000000000001", "240000", "000000001").is_err()
    );
    assert!(
        build_ebu_r99_originator_ref("CN", "UBD", "000000000001", "126000", "000000001").is_err()
    );
    assert!(
        build_ebu_r99_originator_ref("CN", "UBD", "000000000001", "120000", "12345678A").is_err()
    );
}

#[test]
fn bext_extraction_handles_v0_and_v1_payloads() {
    let mut payload = vec![0u8; 412];
    let orig = sample_originator_ref('6');
    payload[288..320].copy_from_slice(&orig);
    payload[346..348].copy_from_slice(&1u16.to_le_bytes());
    let umid = make_basic_umid_slot(0x05, UmidMaterialType::Audio, 3, 0x77);
    payload[348..412].copy_from_slice(&umid);

    let extracted = extract_bext_umid_and_originator_ref(&payload);
    assert!(extracted.is_ok());
    if let Ok((ver, extracted_umid, extracted_orig)) = extracted {
        assert_eq!(ver, 1);
        assert_eq!(extracted_umid, umid);
        assert_eq!(extracted_orig, orig);
    }

    let truncated = extract_bext_umid_and_originator_ref(&payload[0..300]);
    assert!(truncated.is_err());
}

#[test]
fn ledger_detects_duplicate_umid_instance_collision_and_originator_ref() {
    let mut ledger = BwfIdentityLedger::new();
    let rec_a = BwfIdentityRecord {
        asset_id: "asset_a".to_string(),
        bext_version: 2,
        umid_slot: make_basic_umid_slot(0x05, UmidMaterialType::Audio, 1, 0xAA),
        originator_reference: sample_originator_ref('1'),
    };
    let rec_b = BwfIdentityRecord {
        asset_id: "asset_b".to_string(),
        bext_version: 2,
        umid_slot: make_basic_umid_slot(0x05, UmidMaterialType::Audio, 1, 0xAA),
        originator_reference: sample_originator_ref('1'),
    };
    let rec_c = BwfIdentityRecord {
        asset_id: "asset_c".to_string(),
        bext_version: 2,
        umid_slot: make_basic_umid_slot(0x05, UmidMaterialType::Audio, 2, 0xAA),
        originator_reference: sample_originator_ref('2'),
    };

    let audit = ledger.audit_batch(
        &[rec_a, rec_b, rec_c],
        BwfValidationPolicy::broadcast_strict(),
    );
    assert_eq!(audit.total_assets, 3);
    assert_eq!(audit.valid_assets, 3);
    assert_eq!(audit.unique_umids, 2);
    assert_eq!(audit.unique_material_numbers, 1);
    assert_eq!(audit.unique_originator_refs, 2);
    assert!(!audit.is_all_clean());
    assert!(
        audit
            .ledger_issues
            .iter()
            .any(|i| i.severity == BwfIssueSeverity::Error && i.code == BwfIssueCode::DuplicateUmid)
    );
    assert!(audit.ledger_issues.iter().any(|i| {
        i.severity == BwfIssueSeverity::Error && i.code == BwfIssueCode::DuplicateOriginatorRef
    }));
    assert!(audit.ledger_issues.iter().any(|i| {
        i.severity == BwfIssueSeverity::Warning
            && i.code == BwfIssueCode::DuplicateMaterialNumberDifferentInstance
    }));
}
