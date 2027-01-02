use super::{
    BextChunk, BwfError, BwfLoudnessMetadata, BwfOriginationDateTime, BwfTimeReference, BwfUmid,
    BwfVersion, LoudnessProfile, parse_coding_history,
};

fn sample_smpte_basic_umid() -> [u8; 32] {
    let mut u = [0u8; 32];
    u[..12].copy_from_slice(&[
        0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0F, 0x20,
    ]);
    u[12] = 0x13;
    u[31] = 0x42;
    u
}

fn sample_v2_chunk() -> BextChunk {
    BextChunk {
        description: "Broadcast Master Mix".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBDAW20270102REF".to_string(),
        origination_datetime: BwfOriginationDateTime {
            year: 2027,
            month: 1,
            day: 2,
            hour: 10,
            minute: 18,
            second: 47,
        },
        time_reference: BwfTimeReference::from_le_parts(48_000 * 30, 0),
        version: BwfVersion::V2,
        umid: BwfUmid::Basic(sample_smpte_basic_umid()),
        loudness: BwfLoudnessMetadata {
            integrated_lufs_x100: Some(-2300),
            loudness_range_lu_x100: Some(720),
            max_true_peak_dbtp_x100: Some(-120),
            max_momentary_lufs_x100: Some(-1750),
            max_short_term_lufs_x100: Some(-2010),
        },
        reserved: [0u8; 180],
        coding_history: "A=PCM\r\nF=48000\r\nW=24\r\nM=stereo\r\n".to_string(),
    }
}

#[test]
fn round_trip_encode_parse_v2_chunk() -> Result<(), BwfError> {
    let chunk = sample_v2_chunk();
    let encoded = chunk.encode_bext();
    assert!(encoded.len() >= 602);
    let parsed = BextChunk::parse_bext(&encoded, true)?;
    assert_eq!(parsed, chunk);
    let report = parsed.validate_bext(48_000, true, true)?;
    assert_eq!(report.version, BwfVersion::V2);
    assert_eq!(report.umid_kind, "basic-32");
    assert_eq!(report.time_reference_samples, 1_440_000);
    assert_eq!(report.duration_seconds_text, "30.000000");
    assert!(report.fields_present.contains("UMID"));
    assert!(report.fields_present.contains("Loudness"));
    assert!(report.fields_present.contains("CodingHistory"));
    assert_eq!(
        report
            .metrics
            .get("coding_history_entries")
            .map(String::as_str),
        Some("4")
    );
    Ok(())
}

#[test]
fn reject_short_chunk() {
    let short = vec![0u8; 100];
    let err = BextChunk::parse_bext(&short, true);
    assert_eq!(
        err,
        Err(BwfError::ChunkTooShort {
            actual: 100,
            minimum: 602
        })
    );
}

#[test]
fn reject_invalid_version() {
    let chunk = sample_v2_chunk();
    let mut raw = chunk.encode_bext();
    raw[346..348].copy_from_slice(&3u16.to_le_bytes());
    let err = BextChunk::parse_bext(&raw, true);
    assert_eq!(err, Err(BwfError::InvalidVersion { version: 3 }));
}

#[test]
fn reject_invalid_dates_and_times() {
    let chunk = sample_v2_chunk();
    let mut bad_date = chunk.encode_bext();
    bad_date[320..330].copy_from_slice(b"2026-02-29");
    assert!(matches!(
        BextChunk::parse_bext(&bad_date, true),
        Err(BwfError::InvalidOriginationDate { .. })
    ));

    let mut leap_date = chunk.encode_bext();
    leap_date[320..330].copy_from_slice(b"2024-02-29");
    assert!(BextChunk::parse_bext(&leap_date, true).is_ok());

    let mut bad_time = chunk.encode_bext();
    bad_time[330..338].copy_from_slice(b"24:00:00");
    assert!(matches!(
        BextChunk::parse_bext(&bad_time, true),
        Err(BwfError::InvalidOriginationTime { .. })
    ));
}

#[test]
fn reject_non_zero_reserved_in_strict_mode() -> Result<(), BwfError> {
    let chunk = sample_v2_chunk();
    let mut raw = chunk.encode_bext();
    raw[450] = 0xAA;
    let strict_err = BextChunk::parse_bext(&raw, true);
    assert_eq!(
        strict_err,
        Err(BwfError::ReservedNotZero {
            offset: 450,
            byte: 0xAA
        })
    );
    let lenient = BextChunk::parse_bext(&raw, false)?;
    assert_eq!(lenient.reserved[450 - 422], 0xAA);
    Ok(())
}

#[test]
fn reject_non_ascii_description() {
    let chunk = sample_v2_chunk();
    let mut raw = chunk.encode_bext();
    raw[4] = 0xC3;
    let err = BextChunk::parse_bext(&raw, true);
    assert_eq!(
        err,
        Err(BwfError::NonAsciiField {
            field: "Description",
            byte: 0xC3,
            offset: 4
        })
    );
}

#[test]
fn time_reference_64bit_and_day_bound() -> Result<(), BwfError> {
    let tr = BwfTimeReference::from_le_parts(0x1122_3344, 0x0000_0001);
    let (low, high) = tr.to_le_parts();
    assert_eq!(low, 0x1122_3344);
    assert_eq!(high, 0x0000_0001);
    assert_eq!(tr.samples, 0x0000_0001_1122_3344);
    assert!(matches!(
        tr.validate_within_day(48_000),
        Err(BwfError::InvalidTimeReference { .. })
    ));
    assert_eq!(
        tr.validate_within_day(0),
        Err(BwfError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    let ok_tr = BwfTimeReference::from_le_parts(48_000 * 86_400, 0);
    let secs = ok_tr.duration_seconds(48_000)?;
    assert!((secs - 86_400.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn umid_empty_basic_extended_and_ul_validation() -> Result<(), BwfError> {
    let empty = BwfUmid::from_bext_field(&[0u8; 64])?;
    assert_eq!(empty, BwfUmid::Empty);
    assert!(empty.validate_smpte_ul().is_ok());
    assert_eq!(empty.to_hex(), "");

    let mut bad_raw = [0u8; 64];
    bad_raw[0] = 0xDE;
    bad_raw[1] = 0xAD;
    let bad = BwfUmid::from_bext_field(&bad_raw)?;
    assert!(matches!(
        bad.validate_smpte_ul(),
        Err(BwfError::InvalidUmidUniversalLabel { .. })
    ));

    let mut ext_raw = [0u8; 64];
    ext_raw[..32].copy_from_slice(&sample_smpte_basic_umid());
    ext_raw[63] = 0x77;
    let ext = BwfUmid::from_bext_field(&ext_raw)?;
    assert_eq!(ext.kind_name(), "extended-64");
    assert!(ext.validate_smpte_ul().is_ok());
    assert_eq!(ext.to_hex().len(), 128);
    Ok(())
}

#[test]
fn loudness_profile_compliance_checks() -> Result<(), BwfError> {
    let chunk = sample_v2_chunk();
    let ebu = chunk
        .loudness
        .evaluate_profile(LoudnessProfile::EbuR128Broadcast)?;
    assert!(ebu.compliant);
    assert!(ebu.issues.is_empty());

    let atsc = chunk.loudness.evaluate_profile(LoudnessProfile::AtscA85)?;
    assert!(!atsc.compliant);
    assert_eq!(atsc.issues.len(), 1);

    let stream = chunk
        .loudness
        .evaluate_profile(LoudnessProfile::StreamingStandard)?;
    assert!(!stream.compliant);
    assert_eq!(stream.issues.len(), 1);

    let empty = BwfLoudnessMetadata::empty();
    assert_eq!(
        empty.evaluate_profile(LoudnessProfile::EbuR128Broadcast),
        Err(BwfError::MissingRequiredProfileField {
            field: "LoudnessValue"
        })
    );
    Ok(())
}

#[test]
fn v2_requires_loudness_when_flagged() -> Result<(), BwfError> {
    let mut chunk = sample_v2_chunk();
    chunk.loudness = BwfLoudnessMetadata::empty();
    assert_eq!(
        chunk.validate_bext(48_000, true, false),
        Err(BwfError::MissingV2LoudnessMetadata)
    );
    let lenient = chunk.validate_bext(48_000, false, false)?;
    assert!(!lenient.fields_present.contains("Loudness"));
    Ok(())
}

#[test]
fn loudness_range_and_coding_history_errors() -> Result<(), BwfError> {
    let mut chunk = sample_v2_chunk();
    chunk.loudness.integrated_lufs_x100 = Some(500);
    assert!(matches!(
        chunk.loudness.validate_ranges(),
        Err(BwfError::LoudnessOutOfRange {
            field: "LoudnessValue",
            ..
        })
    ));

    let dup = parse_coding_history(b"A=PCM\r\na=MPEG\r\n");
    assert_eq!(
        dup,
        Err(BwfError::DuplicateCodingHistoryKey {
            key: "A".to_string(),
            first_line: 1,
            second_line: 2
        })
    );

    let bad_line = parse_coding_history(b"NO_EQUALS\r\n");
    assert!(matches!(
        bad_line,
        Err(BwfError::InvalidCodingHistoryLine { line_index: 1, .. })
    ));

    let valid = parse_coding_history(b"A=PCM\r\nF=48000\r\n\0\0")?;
    assert_eq!(valid.len(), 2);
    assert_eq!(valid[0].key, "A");
    assert_eq!(valid[1].value, "48000");
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = BwfError::InvalidVersion { version: 9 };
    let msg = err.to_string();
    assert!(msg.contains("不支持的 bext 版本号"));
}
