use super::{
    BextChunkSpec, BextDate, BextSpecRegistry, BextTime, BextVersion, BwfSpecError,
    EbuR128Loudness, LoudnessComplianceProfile, SmpteUmid, SmpteUmidKind, TimeReference,
};

fn sample_basic_umid() -> SmpteUmid {
    let mut raw = [0u8; 64];
    raw[0] = 0x06;
    raw[1] = 0x0A;
    raw[2] = 0x2B;
    raw[3] = 0x34;
    raw[4] = 0x01;
    raw[5] = 0x01;
    raw[6] = 0x01;
    raw[7] = 0x05;
    raw[31] = 0x42;
    match SmpteUmid::from_bytes(&raw) {
        Ok(u) => u,
        Err(_) => SmpteUmid::empty(),
    }
}

fn sample_extended_umid() -> SmpteUmid {
    let mut raw = [0u8; 64];
    raw[0] = 0x06;
    raw[1] = 0x0A;
    raw[2] = 0x2B;
    raw[3] = 0x34;
    raw[12] = 0x01;
    raw[32] = 0xAA;
    raw[63] = 0x55;
    match SmpteUmid::from_bytes(&raw) {
        Ok(u) => u,
        Err(_) => SmpteUmid::empty(),
    }
}

fn sample_bext_v2() -> BextChunkSpec {
    BextChunkSpec {
        description: String::from("Master Stereo Mix"),
        originator: String::from("UnboundDAW"),
        originator_reference: String::from("UBD202701020001"),
        origination_date: BextDate {
            year: 2027,
            month: 1,
            day: 2,
        },
        origination_time: BextTime {
            hour: 18,
            minute: 30,
            second: 45,
        },
        time_reference: TimeReference::from_u64(48_000 * 3600),
        version: BextVersion::V2,
        umid: sample_basic_umid(),
        loudness: EbuR128Loudness {
            loudness_value_c: Some(-2300),
            loudness_range_c: Some(850),
            max_true_peak_c: Some(-120),
            max_momentary_c: Some(-1750),
            max_short_term_c: Some(-2000),
        },
        reserved_nonzero_count: 0,
        coding_history: String::from("A=PCM,F=48000,W=24,M=stereo\r\n"),
    }
}

#[test]
fn roundtrip_encode_parse_bext_v2() {
    let spec = sample_bext_v2();
    let encoded = spec.encode_bytes();
    assert!(encoded.is_ok());
    let bytes = encoded.unwrap_or_default();
    assert_eq!(bytes.len(), 602 + spec.coding_history.len());

    let parsed = BextChunkSpec::parse_bytes(&bytes);
    assert!(parsed.is_ok());
    if let Ok(decoded) = parsed {
        assert_eq!(decoded, spec);
        assert!(decoded.validate_strict(48_000).is_ok());
    }
}

#[test]
fn reject_too_short_bext_payload() {
    let bytes = vec![0u8; 601];
    let err = BextChunkSpec::parse_bytes(&bytes);
    assert_eq!(
        err,
        Err(BwfSpecError::DataTooShort {
            actual: 601,
            expected: 602
        })
    );
}

#[test]
fn validate_smpte_umid_variants() {
    assert_eq!(SmpteUmid::empty().validate(), Ok(SmpteUmidKind::Empty));
    assert_eq!(sample_basic_umid().validate(), Ok(SmpteUmidKind::Basic32));
    assert_eq!(
        sample_extended_umid().validate(),
        Ok(SmpteUmidKind::Extended64)
    );

    let mut bad_prefix = [0u8; 64];
    bad_prefix[0] = 0xFF;
    let bad = SmpteUmid::from_bytes(&bad_prefix);
    assert!(bad.is_ok());
    if let Ok(u) = bad {
        assert_eq!(u.validate(), Err(BwfSpecError::InvalidUmidPrefix));
    }

    let mut partial = [0u8; 64];
    partial[40] = 0x01;
    let part = SmpteUmid::from_bytes(&partial);
    assert!(part.is_ok());
    if let Ok(u) = part {
        assert_eq!(u.validate(), Err(BwfSpecError::PartialExtendedUmid));
    }

    assert_eq!(
        SmpteUmid::from_bytes(&[0u8; 32]),
        Err(BwfSpecError::InvalidUmidLength(32))
    );
}

#[test]
fn validate_ebu_r128_loudness_and_compliance() {
    let spec = sample_bext_v2();
    let report = spec
        .loudness
        .check_compliance(LoudnessComplianceProfile::EbuR128Broadcast);
    assert!(report.is_compliant);
    assert!(report.violations.is_empty());
    assert_eq!(report.delta_c, Some(0));

    let stream_report = spec
        .loudness
        .check_compliance(LoudnessComplianceProfile::StreamingStandard);
    assert!(!stream_report.is_compliant);
    assert!(!stream_report.violations.is_empty());

    assert_eq!(
        spec.loudness.validate_for_version(BextVersion::V1),
        Err(BwfSpecError::LoudnessNotAllowedInVersion { version: 1 })
    );

    let undef = EbuR128Loudness::from_raw_fields(0x7FFF, 0x7FFF, 0x7FFF, 0x7FFF, 0x7FFF);
    assert_eq!(undef.defined_count(), 0);
    assert!(undef.validate_for_version(BextVersion::V1).is_ok());
    assert_eq!(undef.to_raw_fields(), [0x7FFF; 5]);

    let bad_tp = EbuR128Loudness {
        max_true_peak_c: Some(2500),
        ..EbuR128Loudness::undefined()
    };
    assert!(bad_tp.validate_for_version(BextVersion::V2).is_err());
}

#[test]
fn validate_time_reference_and_datetime() {
    let tr = TimeReference::from_u64(48_000 * 60);
    let secs = tr.to_seconds(48_000);
    assert!(secs.is_ok());
    if let Ok(s) = secs {
        assert!((s - 60.0).abs() < 1e-9);
    }

    assert_eq!(
        tr.validate_for_sample_rate(1_000),
        Err(BwfSpecError::InvalidSampleRate(1_000))
    );

    let huge = TimeReference::from_u64(u64::MAX);
    assert!(huge.validate_for_sample_rate(48_000).is_err());

    assert_eq!(
        BextDate::parse_ascii(b"2024-02-29"),
        Ok(BextDate {
            year: 2024,
            month: 2,
            day: 29
        })
    );
    assert!(BextDate::parse_ascii(b"2025-02-29").is_err());
    assert!(BextTime::parse_ascii(b"23:59:59").is_ok());
    assert!(BextTime::parse_ascii(b"24:00:00").is_err());
}

#[test]
fn registry_rejects_duplicate_key_and_umid() {
    let mut reg = BextSpecRegistry::new();
    let spec_a = sample_bext_v2();
    let mut spec_b = sample_bext_v2();
    spec_b.description = String::from("Duplicate UMID Track");

    assert!(
        reg.register(String::from("track-a"), spec_a.clone())
            .is_ok()
    );
    assert_eq!(reg.len(), 1);
    assert!(!reg.is_empty());
    assert!(reg.get("track-a").is_some());

    assert!(matches!(
        reg.register(String::from("track-a"), spec_a),
        Err(BwfSpecError::DuplicateRegistryKey(_))
    ));
    assert!(matches!(
        reg.register(String::from("track-b"), spec_b),
        Err(BwfSpecError::DuplicateUmid { .. })
    ));

    let mut spec_c = sample_bext_v2();
    spec_c.umid = sample_extended_umid();
    assert!(reg.register(String::from("track-c"), spec_c).is_ok());
    assert_eq!(reg.len(), 2);
}

#[test]
fn validate_reports_reserved_and_warnings() {
    let mut spec = sample_bext_v2();
    spec.version = BextVersion::V0;
    spec.loudness = EbuR128Loudness::undefined();
    spec.reserved_nonzero_count = 3;
    spec.description = String::new();
    spec.coding_history = String::from("A=PCM");

    let report = spec.validate(48_000);
    assert!(!report.is_valid);
    assert_eq!(report.errors.len(), 1);
    assert!(report.warnings.len() >= 2);
}
