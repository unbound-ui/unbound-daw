use super::*;

fn sample_basic_umid() -> SmpteUmid {
    let mut raw = [0u8; 64];
    raw[0..7].copy_from_slice(&[0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01]);
    raw[7] = 0x05;
    raw[8..12].copy_from_slice(&[0x01, 0x01, 0x0F, 0x10]);
    raw[12] = 0x13;
    raw[13] = 0x00;
    raw[14] = 0x00;
    raw[15] = 0x00;
    raw[16] = 0x12;
    raw[17] = 0x34;
    raw[31] = 0x99;
    SmpteUmid { raw }
}

fn sample_extended_umid() -> SmpteUmid {
    let mut umid = sample_basic_umid();
    umid.raw[12] = 0x33;
    umid.raw[32] = 0x20;
    umid.raw[40] = 0xAB;
    umid.raw[63] = 0x01;
    umid
}

fn sample_v2_metadata() -> BextMetadata {
    BextMetadata {
        description: "Broadcast Master".to_string(),
        originator: "UnboundDAW".to_string(),
        originator_reference: "UBDAW202701020001".to_string(),
        origination_date: "2027-01-02".to_string(),
        origination_time: "09:30:15".to_string(),
        time_reference: 48_000 * 3_600 + 24_000,
        version: BwfVersion::V2,
        umid: sample_basic_umid(),
        loudness_value: -2300,
        loudness_range: 700,
        max_true_peak_level: -100,
        max_momentary_loudness: -1800,
        max_short_term_loudness: -2000,
        coding_history_raw: "A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\n".to_string(),
        coding_history_entries: Vec::new(),
        reserved_nonzero_count: 0,
    }
}

#[test]
fn valid_v2_chunk_round_trip_passes() {
    let meta = sample_v2_metadata();
    let encoded = encode_bext_chunk(&meta);
    let config = BextValidationConfig::default_broadcast();
    let report = match validate_bext_chunk(&encoded, 48_000, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外解析失败: {}", err.message);
            return;
        }
    };
    assert!(report.is_valid());
    assert_eq!(report.umid_status, UmidStatus::Basic32Valid);
    assert_eq!(report.metadata.description, "Broadcast Master");
    assert_eq!(report.metadata.loudness_value, -2300);
    assert_eq!(report.metadata.coding_history_entries.len(), 1);
    let first = &report.metadata.coding_history_entries[0];
    assert_eq!(first.fields.get("A").map(String::as_str), Some("PCM"));
    assert_eq!(first.fields.get("F").map(String::as_str), Some("48000"));
    let summary = match report.time_reference_summary {
        Some(s) => s,
        None => {
            assert!(false, "缺少时间参考摘要");
            return;
        }
    };
    assert_eq!(summary.hours, 1);
    assert_eq!(summary.minutes, 0);
    assert_eq!(summary.secs, 0);
    assert_eq!(summary.sub_second_samples, 24_000);
}

#[test]
fn extended_umid_classifies_properly() {
    let umid = sample_extended_umid();
    assert_eq!(umid.classify(), UmidStatus::Extended64Valid);
}

#[test]
fn short_chunk_returns_error() {
    let short = vec![0u8; 100];
    let config = BextValidationConfig::default_broadcast();
    let err = match validate_bext_chunk(&short, 48_000, &config) {
        Ok(_) => {
            assert!(false, "过短的 bext 块不应通过校验");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err.code, ValidationRuleCode::ChunkTooShort);
}

#[test]
fn v0_rejects_present_umid() {
    let mut meta = sample_v2_metadata();
    meta.version = BwfVersion::V0;
    let encoded = encode_bext_chunk(&meta);
    let config = BextValidationConfig::default_broadcast();
    let report = match validate_bext_chunk(&encoded, 48_000, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {}", err.message);
            return;
        }
    };
    assert!(
        report
            .issue_codes()
            .contains(&ValidationRuleCode::UmidPresentInV0)
    );
}

#[test]
fn v1_requires_umid_when_configured() {
    let mut meta = sample_v2_metadata();
    meta.version = BwfVersion::V1;
    meta.umid = SmpteUmid::zeroed();
    let encoded = encode_bext_chunk(&meta);
    let config = BextValidationConfig::default_broadcast();
    let report = match validate_bext_chunk(&encoded, 48_000, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {}", err.message);
            return;
        }
    };
    assert_eq!(report.umid_status, UmidStatus::Absent);
    assert!(
        report
            .issue_codes()
            .contains(&ValidationRuleCode::UmidMissingForVersion)
    );
}

#[test]
fn invalid_umid_label_and_padding_detected() {
    let mut bad_label = sample_basic_umid();
    bad_label.raw[0] = 0xFF;
    assert_eq!(bad_label.classify(), UmidStatus::InvalidUniversalLabel);

    let mut bad_pad = sample_basic_umid();
    bad_pad.raw[40] = 0x01;
    assert_eq!(bad_pad.classify(), UmidStatus::InvalidLengthOrPadding);

    let mut empty_ext = sample_extended_umid();
    for b in &mut empty_ext.raw[32..64] {
        *b = 0;
    }
    assert_eq!(empty_ext.classify(), UmidStatus::InvalidLengthOrPadding);
}

#[test]
fn date_and_time_validation_covers_leap_years() {
    assert!(parse_origination_date("2024-02-29").is_ok());
    assert!(parse_origination_date("2027-02-29").is_err());
    assert!(parse_origination_date("2027/01/02").is_err());
    assert!(parse_origination_time("23:59:59").is_ok());
    assert!(parse_origination_time("24:00:00").is_err());
}

#[test]
fn coding_history_checks_crlf_unknown_and_duplicate_keys() {
    let raw = "A=PCM,A=MPEG,X=bad,BROKEN\n";
    let (_, issues) = parse_coding_history(raw, true);
    let codes: BTreeSet<ValidationRuleCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&ValidationRuleCode::CodingHistoryLineEnding));
    assert!(codes.contains(&ValidationRuleCode::CodingHistoryDuplicateKey));
    assert!(codes.contains(&ValidationRuleCode::CodingHistoryUnknownKey));
    assert!(codes.contains(&ValidationRuleCode::CodingHistoryMalformed));
}

#[test]
fn reserved_nonzero_and_time_reference_overflow_detected() {
    let mut meta = sample_v2_metadata();
    meta.time_reference = 48_000 * SECONDS_PER_DAY * 10;
    meta.origination_time = "00:00:00".to_string();
    let mut encoded = encode_bext_chunk(&meta);
    encoded[BEXT_RESERVED_OFF + 5] = 0x7A;
    let config = BextValidationConfig::default_broadcast();
    let report = match validate_bext_chunk(&encoded, 48_000, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {}", err.message);
            return;
        }
    };
    let codes = report.issue_codes();
    assert!(codes.contains(&ValidationRuleCode::ReservedBytesNonZero));
    assert!(codes.contains(&ValidationRuleCode::TimeReferenceOverflow));
    assert!(codes.contains(&ValidationRuleCode::TimeReferenceMismatch));
}

#[test]
fn invalid_sample_rate_and_unknown_version_detected() {
    let mut meta = sample_v2_metadata();
    meta.version = BwfVersion::Unknown(9);
    let encoded = encode_bext_chunk(&meta);
    let config = BextValidationConfig::default_broadcast();
    let report = match validate_bext_chunk(&encoded, 1_000, &config) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {}", err.message);
            return;
        }
    };
    let codes = report.issue_codes();
    assert!(codes.contains(&ValidationRuleCode::InvalidSampleRate));
    assert!(codes.contains(&ValidationRuleCode::UnsupportedVersion));
}
