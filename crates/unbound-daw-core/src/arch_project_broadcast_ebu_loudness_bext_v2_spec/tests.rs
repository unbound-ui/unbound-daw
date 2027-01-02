use super::*;

fn sample_header() -> BextHeaderFields {
    let mut umid = [0u8; 64];
    umid[0] = 0x06;
    umid[1] = 0x0A;
    umid[63] = 0x42;
    BextHeaderFields {
        description: String::from("Broadcast Master Mix"),
        originator: String::from("Unbound DAW"),
        originator_reference: String::from("UBD-2027-0001"),
        origination_date: String::from("2027-01-02"),
        origination_time: String::from("17:45:00"),
        time_reference: 48000 * 3600,
        umid,
        coding_history: String::from("A=PCM,F=48000,W=24,M=stereo,T=Unbound\r\n"),
    }
}

fn sample_loudness() -> Result<BextLoudnessFields, BextSpecError> {
    Ok(BextLoudnessFields {
        integrated_loudness: Some(FixedPointCenti::from_parts(-23, -15)?),
        loudness_range: Some(FixedPointCenti::from_parts(6, 50)?),
        max_true_peak: Some(FixedPointCenti::from_parts(-1, -2)?),
        max_momentary: Some(FixedPointCenti::from_parts(-18, -5)?),
        max_short_term: Some(FixedPointCenti::from_parts(-20, -40)?),
    })
}

#[test]
fn test_fixed_point_centi_roundtrip_and_sentinel() -> Result<(), BextSpecError> {
    let neg = FixedPointCenti::from_parts(-23, -5)?;
    assert_eq!(neg.to_raw_i16(), -2305);
    assert_eq!(neg.format_decimal(), "-23.05");
    assert_eq!(FixedPointCenti::parse_decimal("-23.05")?, neg);

    let zero = FixedPointCenti::from_parts(0, 0)?;
    assert_eq!(zero.to_raw_i16(), 0);
    assert_eq!(zero.format_decimal(), "0.00");

    assert_eq!(FixedPointCenti::from_raw_i16(0x7FFF), None);
    assert_eq!(FixedPointCenti::from_raw_i16(0), Some(zero));

    let bad_sign = FixedPointCenti::from_parts(-1, 20);
    assert!(matches!(
        bad_sign,
        Err(BextSpecError::InvalidFixedPointParts { .. })
    ));
    let bad_frac = FixedPointCenti::from_parts(1, 100);
    assert!(matches!(
        bad_frac,
        Err(BextSpecError::InvalidFixedPointParts { .. })
    ));
    Ok(())
}

#[test]
fn test_bext_v2_encode_decode_roundtrip_and_offsets() -> Result<(), BextSpecError> {
    let header = sample_header();
    let loudness = sample_loudness()?;
    let record = BextRecord::new_v2(header.clone(), loudness)?;

    let encoded = encode_bext_chunk(&record)?;
    assert_eq!(encoded.len(), 602 + header.coding_history.len());
    assert_eq!(u16::from_le_bytes([encoded[346], encoded[347]]), 2);
    assert_eq!(encoded[348], 0x06);
    assert_eq!(encoded[411], 0x42);
    assert_eq!(i16::from_le_bytes([encoded[412], encoded[413]]), -2315);
    assert_eq!(i16::from_le_bytes([encoded[414], encoded[415]]), 650);
    assert_eq!(i16::from_le_bytes([encoded[416], encoded[417]]), -102);
    assert_eq!(i16::from_le_bytes([encoded[418], encoded[419]]), -1805);
    assert_eq!(i16::from_le_bytes([encoded[420], encoded[421]]), -2040);
    assert!(encoded[422..602].iter().all(|&b| b == 0));

    let decoded = decode_bext_chunk(&encoded, ReadPolicy::Strict)?;
    assert_eq!(decoded.record, record);
    assert!(decoded.warnings.is_empty());
    Ok(())
}

#[test]
fn test_undefined_loudness_encodes_sentinel_not_zero() -> Result<(), BextSpecError> {
    let loudness = BextLoudnessFields {
        integrated_loudness: Some(FixedPointCenti::from_parts(0, 0)?),
        loudness_range: None,
        max_true_peak: None,
        max_momentary: None,
        max_short_term: None,
    };
    let encoded_bytes = loudness.encode_le_bytes();
    assert_eq!(i16::from_le_bytes([encoded_bytes[0], encoded_bytes[1]]), 0);
    assert_eq!(
        i16::from_le_bytes([encoded_bytes[2], encoded_bytes[3]]),
        0x7FFF
    );
    let decoded = BextLoudnessFields::decode_le_bytes(&encoded_bytes)?;
    assert_eq!(
        decoded.integrated_loudness,
        Some(FixedPointCenti::from_parts(0, 0)?)
    );
    assert_eq!(decoded.loudness_range, None);
    assert_eq!(decoded.defined_count(), 1);
    Ok(())
}

#[test]
fn test_validation_rejects_out_of_range_and_bad_dates() -> Result<(), BextSpecError> {
    let bad_lra = BextLoudnessFields {
        loudness_range: Some(FixedPointCenti::from_parts(-2, 0)?),
        ..BextLoudnessFields::all_undefined()
    };
    assert!(matches!(
        bad_lra.validate(),
        Err(BextSpecError::LoudnessRangeNegative { .. })
    ));

    let bad_tp = BextLoudnessFields {
        max_true_peak: Some(FixedPointCenti::from_parts(25, 0)?),
        ..BextLoudnessFields::all_undefined()
    };
    assert!(matches!(
        bad_tp.validate(),
        Err(BextSpecError::LoudnessOutOfRange {
            field: LoudnessFieldKind::MaxTruePeak,
            ..
        })
    ));

    let mut bad_date = sample_header();
    bad_date.origination_date = String::from("2027-13-02");
    assert!(matches!(
        BextRecord::new_v2(bad_date, BextLoudnessFields::all_undefined()),
        Err(BextSpecError::InvalidDateFormat { .. })
    ));

    let mut bad_time = sample_header();
    bad_time.origination_time = String::from("25:00:00");
    assert!(matches!(
        BextRecord::new_v2(bad_time, BextLoudnessFields::all_undefined()),
        Err(BextSpecError::InvalidTimeFormat { .. })
    ));
    Ok(())
}

#[test]
fn test_strict_vs_compat_lenient_decoding() -> Result<(), BextSpecError> {
    let record = BextRecord::new_v2(sample_header(), sample_loudness()?)?;
    let mut legacy_v1 = encode_bext_chunk(&record)?;
    legacy_v1[346] = 1;
    legacy_v1[347] = 0;

    let strict_err = decode_bext_chunk(&legacy_v1, ReadPolicy::Strict);
    assert!(matches!(
        strict_err,
        Err(BextSpecError::UnexpectedLoudnessInLegacyVersion {
            version: BextVersion::V1
        })
    ));

    let lenient = decode_bext_chunk(&legacy_v1, ReadPolicy::CompatLenient)?;
    assert_eq!(lenient.record.version, BextVersion::V1);
    assert!(lenient.record.loudness.is_all_undefined());
    assert!(
        lenient
            .warnings
            .iter()
            .any(|w| matches!(w, CompatWarning::LoudnessPresentInLegacyVersion { .. }))
    );

    let mut future_chunk = encode_bext_chunk(&record)?;
    future_chunk[346] = 3;
    future_chunk[347] = 0;
    future_chunk[430] = 0x55;
    assert!(matches!(
        decode_bext_chunk(&future_chunk, ReadPolicy::Strict),
        Err(BextSpecError::UnknownVersionStrict { raw_version: 3 })
    ));
    let future_lenient = decode_bext_chunk(&future_chunk, ReadPolicy::CompatLenient)?;
    assert_eq!(future_lenient.record.version, BextVersion::Future(3));
    assert_eq!(future_lenient.record.reserved_nonzero_count, 1);
    assert_eq!(future_lenient.warnings.len(), 2);
    Ok(())
}

#[test]
fn test_downgrade_v2_to_v1_and_v0_with_history_recovery() -> Result<(), BextSpecError> {
    let record = BextRecord::new_v2(sample_header(), sample_loudness()?)?;

    let v1_report = downgrade_bext_record(
        &record,
        BextVersion::V1,
        DowngradeMode::PreserveInCodingHistory,
    )?;
    assert_eq!(v1_report.source_version, BextVersion::V2);
    assert_eq!(v1_report.target_version, BextVersion::V1);
    assert!(v1_report.preserved_in_history);
    assert_eq!(v1_report.dropped_fields.len(), 5);
    assert!(v1_report.record.loudness.is_all_undefined());
    assert!(v1_report.record.has_nonzero_umid());

    let recovered = extract_loudness_from_coding_history(&v1_report.record.header.coding_history);
    assert_eq!(recovered, Some(record.loudness));

    let v0_report =
        downgrade_bext_record(&record, BextVersion::V0, DowngradeMode::DropLoudnessFields)?;
    assert_eq!(v0_report.target_version, BextVersion::V0);
    assert!(!v0_report.preserved_in_history);
    assert!(!v0_report.record.has_nonzero_umid());
    assert!(
        v0_report
            .warnings
            .iter()
            .any(|w| matches!(w, CompatWarning::UmidPresentInV0))
    );

    let v0_encoded = encode_bext_chunk(&v0_report.record)?;
    let v0_decoded = decode_bext_chunk(&v0_encoded, ReadPolicy::Strict)?;
    assert_eq!(v0_decoded.record.version, BextVersion::V0);
    assert!(!v0_decoded.record.has_nonzero_umid());

    let bad_downgrade = downgrade_bext_record(
        &v0_report.record,
        BextVersion::V2,
        DowngradeMode::DropLoudnessFields,
    );
    assert!(matches!(
        bad_downgrade,
        Err(BextSpecError::InvalidDowngradeTarget { .. })
    ));
    Ok(())
}

#[test]
fn test_upgrade_v0_to_v2_and_ledger_operations() -> Result<(), BextSpecError> {
    let base_v0 = BextRecord {
        version: BextVersion::V0,
        header: sample_header(),
        loudness: BextLoudnessFields::all_undefined(),
        reserved_nonzero_count: 0,
    };
    let partial_loudness = BextLoudnessFields {
        integrated_loudness: Some(FixedPointCenti::from_parts(-14, 0)?),
        max_true_peak: Some(FixedPointCenti::from_parts(-1, 0)?),
        ..BextLoudnessFields::all_undefined()
    };
    let upgraded = upgrade_bext_to_v2(&base_v0, partial_loudness)?;
    assert_eq!(upgraded.version, BextVersion::V2);
    assert_eq!(upgraded.loudness.defined_count(), 2);

    let full_v2 = BextRecord::new_v2(sample_header(), sample_loudness()?)?;
    let mut ledger = BextLoudnessLedger::new();
    ledger.insert("clip_b", full_v2)?;
    ledger.insert("clip_a", upgraded)?;
    assert_eq!(ledger.len(), 2);
    assert!(matches!(
        ledger.insert("clip_a", base_v0.clone()),
        Err(BextSpecError::DuplicateClipId { .. })
    ));

    let ids: Vec<String> = ledger.clip_ids().into_iter().collect();
    assert_eq!(ids, vec![String::from("clip_a"), String::from("clip_b")]);

    let summary = ledger.summary();
    assert_eq!(summary.total_clips, 2);
    assert_eq!(summary.v2_count, 2);
    assert_eq!(summary.clips_with_loudness, 2);
    assert_eq!(summary.clips_with_full_loudness, 1);

    let diffs = ledger.diff_loudness("clip_a", "clip_b")?;
    assert_eq!(diffs.len(), 5);

    let err_msg = format!(
        "{}",
        BextSpecError::ChunkTooShort {
            actual: 120,
            expected: 602
        }
    );
    assert!(err_msg.contains("长度不足"));
    assert!(err_msg.contains("602"));
    Ok(())
}
