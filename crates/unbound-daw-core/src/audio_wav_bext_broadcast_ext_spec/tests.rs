use super::*;

fn sample_v2_chunk() -> BextChunk {
    let mut umid = [0u8; 64];
    umid[0] = 0x06;
    umid[1] = 0x0A;
    umid[63] = 0xFE;

    BextChunk {
        description: "Studio Master Take 1".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "UBD202701010001".to_string(),
        origination_date: "2027-01-01".to_string(),
        origination_time: "19:30:45".to_string(),
        time_reference: 48_000 * 125,
        version: BextVersion::V2,
        umid,
        loudness: BextLoudness {
            loudness_value: -1400,
            loudness_range: 650,
            max_true_peak_level: -100,
            max_momentary_loudness: -920,
            max_short_term_loudness: -1150,
        },
        reserved: [0u8; 180],
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\n".to_string(),
    }
}

#[test]
fn roundtrip_v2_encode_decode_strict() -> Result<(), BextError> {
    let chunk = sample_v2_chunk();
    let encoded = chunk.encode()?;
    assert_eq!(encoded.len(), 602 + chunk.coding_history.len());
    let decoded = BextChunk::decode(&encoded)?;
    let strict = BextChunk::decode_strict(&encoded)?;
    assert_eq!(decoded, chunk);
    assert_eq!(strict, chunk);
    Ok(())
}

#[test]
fn version_0_and_1_compatibility() -> Result<(), BextError> {
    let v0 = BextChunk {
        version: BextVersion::V0,
        umid: [0u8; 64],
        loudness: BextLoudness::default(),
        ..sample_v2_chunk()
    };
    let enc0 = v0.encode()?;
    assert_eq!(BextChunk::decode_strict(&enc0)?, v0);

    let mut umid = [0u8; 64];
    umid[0] = 0xAA;
    let v1 = BextChunk {
        version: BextVersion::V1,
        umid,
        loudness: BextLoudness::default(),
        ..sample_v2_chunk()
    };
    let enc1 = v1.encode()?;
    assert_eq!(BextChunk::decode_strict(&enc1)?, v1);

    let bad_v0 = BextChunk {
        version: BextVersion::V0,
        umid,
        loudness: BextLoudness::default(),
        ..sample_v2_chunk()
    };
    assert_eq!(bad_v0.encode(), Err(BextError::NonZeroV0Umid));

    let bad_v1 = BextChunk {
        version: BextVersion::V1,
        umid,
        loudness: BextLoudness {
            loudness_value: -1400,
            ..BextLoudness::default()
        },
        ..sample_v2_chunk()
    };
    assert_eq!(
        bad_v1.encode(),
        Err(BextError::NonZeroLegacyLoudness { version: 1 })
    );
    Ok(())
}

#[test]
fn reject_short_chunk_and_bad_version() {
    let short = vec![0u8; 601];
    assert_eq!(
        BextChunk::decode(&short),
        Err(BextError::ChunkTooShort {
            actual: 601,
            minimum: 602,
        })
    );

    let mut bad_ver = vec![0u8; 602];
    bad_ver[346..348].copy_from_slice(&3u16.to_le_bytes());
    assert_eq!(
        BextChunk::decode(&bad_ver),
        Err(BextError::UnsupportedVersion { version: 3 })
    );
}

#[test]
fn date_and_time_validation_including_leap_year() -> Result<(), BextError> {
    let mut leap = sample_v2_chunk();
    leap.origination_date = "2024-02-29".to_string();
    let enc_leap = leap.encode()?;
    assert_eq!(BextChunk::decode_strict(&enc_leap)?, leap);

    let mut non_leap = sample_v2_chunk();
    non_leap.origination_date = "2027-02-29".to_string();
    assert!(matches!(
        non_leap.encode(),
        Err(BextError::InvalidDateValue { .. })
    ));

    let mut bad_date_fmt = sample_v2_chunk();
    bad_date_fmt.origination_date = "2027/01/01".to_string();
    assert!(matches!(
        bad_date_fmt.encode(),
        Err(BextError::InvalidDateFormat { .. })
    ));

    let mut bad_time_fmt = sample_v2_chunk();
    bad_time_fmt.origination_time = "12-00-00".to_string();
    assert!(matches!(
        bad_time_fmt.encode(),
        Err(BextError::InvalidTimeFormat { .. })
    ));

    let mut bad_time_val = sample_v2_chunk();
    bad_time_val.origination_time = "24:00:00".to_string();
    assert!(matches!(
        bad_time_val.encode(),
        Err(BextError::InvalidTimeValue { .. })
    ));
    Ok(())
}

#[test]
fn reserved_bytes_and_field_length_guards() -> Result<(), BextError> {
    let chunk = sample_v2_chunk();
    let mut encoded = chunk.encode()?;
    encoded[422] = 0x55;

    let decoded = BextChunk::decode(&encoded)?;
    assert_eq!(decoded.reserved[0], 0x55);
    assert_eq!(
        BextChunk::decode_strict(&encoded),
        Err(BextError::NonZeroReserved {
            index: 0,
            value: 0x55,
        })
    );

    let mut too_long = sample_v2_chunk();
    too_long.description = "A".repeat(257);
    assert_eq!(
        too_long.encode(),
        Err(BextError::FieldTooLong {
            field: "description",
            len: 257,
            max: 256,
        })
    );

    let mut bad_orig = sample_v2_chunk();
    bad_orig.originator = "B".repeat(33);
    assert_eq!(
        bad_orig.encode(),
        Err(BextError::FieldTooLong {
            field: "originator",
            len: 33,
            max: 32,
        })
    );
    Ok(())
}

#[test]
fn coding_history_crlf_and_trailing_nul_trim() -> Result<(), BextError> {
    let chunk = sample_v2_chunk();
    let mut encoded = chunk.encode()?;
    encoded.extend_from_slice(&[0u8, 0u8, 0u8]);

    let decoded = BextChunk::decode_strict(&encoded)?;
    assert_eq!(decoded.coding_history, chunk.coding_history);

    let mut bare_lf = sample_v2_chunk();
    bare_lf.coding_history = "A=PCM\nB=EXT".to_string();
    assert!(matches!(
        bare_lf.encode(),
        Err(BextError::InvalidCodingHistoryLineEnding { index: 5 })
    ));

    let mut bare_cr = sample_v2_chunk();
    bare_cr.coding_history = "A=PCM\rB=EXT".to_string();
    assert!(matches!(
        bare_cr.encode(),
        Err(BextError::InvalidCodingHistoryLineEnding { index: 5 })
    ));
    Ok(())
}

#[test]
fn time_reference_and_loudness_conversions() -> Result<(), BextError> {
    let mut chunk = sample_v2_chunk();
    chunk.set_time_reference_seconds(12.5, 48_000)?;
    assert_eq!(chunk.time_reference, 600_000);
    let secs = chunk.time_reference_seconds(48_000)?;
    assert!((secs - 12.5).abs() < 1e-9);

    assert_eq!(
        time_reference_to_seconds(100, 0),
        Err(BextError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    assert!(matches!(
        seconds_to_time_reference(-1.0, 48_000),
        Err(BextError::InvalidSeconds { .. })
    ));

    assert_eq!(loudness_f64_to_i16(-14.23)?, -1423);
    assert!((loudness_i16_to_f64(-1423) + 14.23).abs() < 1e-9);
    assert_eq!(
        loudness_i16_to_option_f64(BextChunk::loudness_unspecified_sentinel()),
        None
    );
    assert_eq!(option_f64_to_loudness_i16(None)?, -32768);
    assert!(matches!(
        loudness_f64_to_i16(400.0),
        Err(BextError::LoudnessOutOfRange { .. })
    ));

    let unspec = BextLoudness::unspecified();
    assert_eq!(unspec.loudness_value_lufs(), None);
    assert_eq!(unspec.loudness_range_lu(), None);
    assert_eq!(unspec.max_true_peak_dbtp(), None);
    assert_eq!(unspec.max_momentary_lufs(), None);
    assert_eq!(unspec.max_short_term_lufs(), None);
    Ok(())
}

#[test]
fn digest_determinism_and_error_display_chinese() -> Result<(), BextError> {
    let chunk = sample_v2_chunk();
    let d1 = chunk.digest()?;
    let d2 = chunk.digest()?;
    assert_eq!(d1, d2);
    assert_ne!(d1, 0);

    let summary = chunk.summary_map();
    assert_eq!(
        summary.get("originator").map(String::as_str),
        Some("Unbound DAW")
    );

    let msg = BextError::NonZeroReserved {
        index: 4,
        value: 0x0A,
    }
    .to_string();
    assert!(msg.contains("保留区域"));
    let empty_hash = fnv1a_64(&[]);
    assert_eq!(empty_hash, 0xcbf2_9ce4_8422_2325);
    Ok(())
}
