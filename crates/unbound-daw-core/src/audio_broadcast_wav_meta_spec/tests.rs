use super::*;

fn sample_v2_metadata() -> BwfMetadata {
    let mut umid = [0u8; 64];
    umid[0] = 0x06;
    umid[1] = 0x0A;
    umid[63] = 0x55;
    BwfMetadata {
        description: "Studio Master Take 01".to_string(),
        originator: "Unbound-DAW".to_string(),
        originator_reference: "UBD202612310001".to_string(),
        origination_date: "2026-12-31".to_string(),
        origination_time: "15:30:45".to_string(),
        time_reference: 48_000 * 3600 + 1234,
        version: BwfVersion::V2,
        umid,
        loudness: BwfLoudnessMetadata::ebu_r128_target(),
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=MainBus\r\n".to_string(),
    }
}

#[test]
fn roundtrip_v2_chunk_and_payload() -> Result<(), BwfMetaError> {
    let meta = sample_v2_metadata();
    let report = validate_bwf_metadata(&meta)?;
    assert_eq!(bext_fixed_header_len(), 602);
    assert_eq!(report.byte_length, 602 + meta.coding_history.len());
    assert!(report.has_umid);
    assert!(report.has_loudness);
    assert!(report.warnings.is_empty());

    let payload = encode_bext_payload(&meta)?;
    assert_eq!(payload.len(), report.byte_length);
    let decoded_payload = decode_bext_payload(&payload)?;
    assert_eq!(decoded_payload, meta);

    let chunk = encode_bext_chunk(&meta)?;
    assert_eq!(chunk.len(), report.chunk_total_bytes);
    assert_eq!(chunk.len() % 2, 0);
    let decoded_chunk = decode_bext_chunk(&chunk)?;
    assert_eq!(decoded_chunk, meta);
    Ok(())
}

#[test]
fn odd_coding_history_gets_even_padding() -> Result<(), BwfMetaError> {
    let mut meta = sample_v2_metadata();
    meta.coding_history = "A=PCM\r\n".to_string();
    assert_eq!(meta.coding_history.len(), 7);
    let report = validate_bwf_metadata(&meta)?;
    assert_eq!(report.byte_length, 609);
    assert_eq!(report.padded_byte_length, 610);
    assert_eq!(report.chunk_total_bytes, 618);
    let chunk = encode_bext_chunk(&meta)?;
    assert_eq!(chunk.len(), 618);
    assert_eq!(chunk[chunk.len() - 1], 0);
    let decoded = decode_bext_chunk(&chunk)?;
    assert_eq!(decoded.coding_history, "A=PCM\r\n");
    Ok(())
}

#[test]
fn version_rules_reject_mismatched_fields() {
    let mut v0_with_umid = sample_v2_metadata();
    v0_with_umid.version = BwfVersion::V0;
    v0_with_umid.loudness = BwfLoudnessMetadata::zeroed();
    assert_eq!(
        validate_bwf_metadata(&v0_with_umid),
        Err(BwfMetaError::VersionUmidMismatch { version: 0 })
    );

    let mut v1_with_loudness = sample_v2_metadata();
    v1_with_loudness.version = BwfVersion::V1;
    assert_eq!(
        validate_bwf_metadata(&v1_with_loudness),
        Err(BwfMetaError::VersionLoudnessMismatch { version: 1 })
    );

    assert_eq!(
        BwfVersion::from_u16(3),
        Err(BwfMetaError::UnsupportedVersion { version: 3 })
    );
}

#[test]
fn date_and_time_validation_cover_leap_years() {
    assert!(validate_date("2024-02-29").is_ok());
    assert!(validate_date("2000-02-29").is_ok());
    assert!(validate_date("1900-02-29").is_err());
    assert!(validate_date("2026-02-29").is_err());
    assert!(validate_date("2026-13-01").is_err());
    assert!(validate_date("2026/12/31").is_err());

    assert!(validate_time("00:00:00").is_ok());
    assert!(validate_time("23:59:59").is_ok());
    assert!(validate_time("24:00:00").is_err());
    assert!(validate_time("12:60:00").is_err());
    assert!(validate_time("12:00:60").is_err());
    assert!(validate_time("12-00-00").is_err());
}

#[test]
fn field_length_and_ascii_checks() {
    let too_long = "A".repeat(257);
    assert_eq!(
        validate_ascii_field("description", &too_long, 256),
        Err(BwfMetaError::FieldTooLong {
            field: "description",
            max_bytes: 256,
            actual_bytes: 257,
        })
    );
    assert!(matches!(
        validate_ascii_field("description", "中文", 256),
        Err(BwfMetaError::NonAsciiCharacter {
            field: "description",
            byte_index: 0,
            ..
        })
    ));
}

#[test]
fn loudness_unset_and_out_of_range() {
    let unset = BwfLoudnessMetadata::unset();
    assert!(unset.is_unset());
    assert!(unset.validate().is_ok());

    let mut invalid = BwfLoudnessMetadata::ebu_r128_target();
    invalid.loudness_value = 100;
    assert_eq!(
        invalid.validate(),
        Err(BwfMetaError::InvalidLoudnessValue {
            field: "loudness_value",
            raw_value: 100,
            min: -9999,
            max: 0,
        })
    );
}

#[test]
fn coding_history_formatting_and_validation() -> Result<(), BwfMetaError> {
    let entries = [CodingHistoryEntry {
        algorithm: "PCM".to_string(),
        frequency_hz: 96_000,
        bit_rate_kbps: Some(4608),
        word_length_bits: 24,
        mode: "stereo".to_string(),
        text: "Master".to_string(),
    }];
    let formatted = format_coding_history_entries(&entries)?;
    assert_eq!(formatted, "A=PCM,F=96000,B=4608,W=24,M=stereo,T=Master\r\n");
    assert!(validate_coding_history(&formatted).is_ok());
    assert_eq!(
        validate_coding_history("A=PCM\n"),
        Err(BwfMetaError::InvalidCodingHistory {
            detail: "换行符必须使用回车换行序列",
        })
    );
    Ok(())
}

#[test]
fn decode_errors_and_time_reference_conversion() -> Result<(), BwfMetaError> {
    assert_eq!(
        decode_bext_chunk(b"bext"),
        Err(BwfMetaError::InvalidChunkHeader {
            detail: "块头长度不足 8 字节",
        })
    );
    assert_eq!(
        decode_bext_chunk(b"fmt \x00\x00\x00\x00"),
        Err(BwfMetaError::InvalidChunkHeader {
            detail: "块标识不是 bext",
        })
    );
    assert_eq!(
        decode_bext_payload(&[0u8; 10]),
        Err(BwfMetaError::TruncatedPayload {
            expected_bytes: 602,
            actual_bytes: 10,
        })
    );

    let samples = time_reference_from_seconds(12.5, 48_000)?;
    assert_eq!(samples, 600_000);
    let secs = seconds_from_time_reference(samples, 48_000)?;
    assert!((secs - 12.5).abs() < 1e-9);
    assert_eq!(
        time_reference_from_seconds(-1.0, 48_000),
        Err(BwfMetaError::InvalidTimeSeconds)
    );
    assert_eq!(
        seconds_from_time_reference(0, 0),
        Err(BwfMetaError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    Ok(())
}

#[test]
fn warnings_and_chinese_error_display() -> Result<(), BwfMetaError> {
    let meta = BwfMetadata {
        description: String::new(),
        originator: String::new(),
        originator_reference: String::new(),
        origination_date: "2026-12-31".to_string(),
        origination_time: "08:00:00".to_string(),
        time_reference: 0,
        version: BwfVersion::V1,
        umid: [0u8; 64],
        loudness: BwfLoudnessMetadata::zeroed(),
        coding_history: String::new(),
    };
    let report = validate_bwf_metadata(&meta)?;
    assert_eq!(report.warnings.len(), 3);
    assert!(!report.has_umid);
    assert!(!report.has_loudness);

    let errors = [
        BwfMetaError::FieldTooLong {
            field: "description",
            max_bytes: 256,
            actual_bytes: 300,
        },
        BwfMetaError::NonAsciiCharacter {
            field: "originator",
            byte_index: 1,
            byte_value: 0xFF,
        },
        BwfMetaError::InvalidDateFormat {
            value: "bad".to_string(),
        },
        BwfMetaError::InvalidTimeFormat {
            value: "bad".to_string(),
        },
        BwfMetaError::UnsupportedVersion { version: 9 },
        BwfMetaError::InvalidLoudnessValue {
            field: "loudness_range",
            raw_value: -1,
            min: 0,
            max: 9999,
        },
        BwfMetaError::InvalidCodingHistory { detail: "为空" },
        BwfMetaError::InvalidChunkHeader { detail: "错误" },
        BwfMetaError::TruncatedPayload {
            expected_bytes: 602,
            actual_bytes: 12,
        },
        BwfMetaError::VersionUmidMismatch { version: 0 },
        BwfMetaError::VersionLoudnessMismatch { version: 1 },
        BwfMetaError::InvalidSampleRate { sample_rate_hz: 0 },
        BwfMetaError::InvalidTimeSeconds,
        BwfMetaError::LengthOverflow,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
