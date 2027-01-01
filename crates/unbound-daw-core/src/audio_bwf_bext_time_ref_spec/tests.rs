use super::{
    BextLoudness, BextMetadata, BextTimeRefError, BextUmid, BextValidationOptions, BextVersion,
    OriginationDate, OriginationTime, SmpteTimecode, TimeReference64, TimecodeFrameRate,
    UmidStatus, audit_bext_payload, fnv1a_64, time_reference_to_timecode,
    timecode_to_time_reference,
};

fn build_sample_v2_meta() -> Result<BextMetadata, BextTimeRefError> {
    let mut umid_bytes = [0u8; 64];
    umid_bytes[12] = 0x13;
    umid_bytes[16] = 0xAA;
    let umid = BextUmid::from_slice(&umid_bytes)?;
    Ok(BextMetadata {
        description: "Studio Master Take 04".to_string(),
        originator: "Unbound DAW".to_string(),
        originator_reference: "REF20260001".to_string(),
        origination_date: Some(OriginationDate::new(2024, 2, 29)?),
        origination_time: Some(OriginationTime::new(14, 35, 59)?),
        time_reference: TimeReference64::from_parts(0x1234_5678, 0x0000_0002),
        version: BextVersion::V2,
        umid,
        loudness: BextLoudness {
            loudness_value: Some(-2300),
            loudness_range: Some(650),
            max_true_peak_level: Some(-100),
            max_momentary_loudness: Some(-1850),
            max_short_term_loudness: Some(-2010),
        },
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=Unbound\r\n".to_string(),
    })
}

#[test]
fn roundtrip_v2_payload_and_riff_chunk() -> Result<(), BextTimeRefError> {
    let meta = build_sample_v2_meta()?;
    let payload = meta.encode_payload()?;
    let decoded = BextMetadata::decode_payload(&payload)?;
    assert_eq!(decoded, meta);
    assert_eq!(decoded.umid.status(), UmidStatus::Basic);
    assert_eq!(decoded.time_reference.low(), 0x1234_5678);
    assert_eq!(decoded.time_reference.high(), 0x0000_0002);

    let mut odd_meta = meta;
    odd_meta.coding_history = "A=PCM,F=48000\r\n".to_string();
    assert_eq!(odd_meta.coding_history.len() % 2, 1);
    let chunk = odd_meta.encode_riff_chunk()?;
    assert_eq!(chunk.len() % 2, 0);
    let decoded_chunk = BextMetadata::decode_riff_chunk(&chunk, BextValidationOptions::default())?;
    assert_eq!(decoded_chunk, odd_meta);

    let mut bad_pad = chunk;
    let last_idx = bad_pad.len() - 1;
    bad_pad[last_idx] = 0x55;
    let err = BextMetadata::decode_riff_chunk(&bad_pad, BextValidationOptions::default());
    assert!(matches!(
        err,
        Err(BextTimeRefError::NonZeroPadByte { value: 0x55 })
    ));
    Ok(())
}

#[test]
fn origination_date_and_time_validation() -> Result<(), BextTimeRefError> {
    assert!(OriginationDate::is_leap_year(2000));
    assert!(OriginationDate::is_leap_year(2024));
    assert!(!OriginationDate::is_leap_year(1900));
    assert!(!OriginationDate::is_leap_year(2025));

    let leap = OriginationDate::new(2024, 2, 29)?;
    assert_eq!(leap.format_iso(), "2024-02-29");
    assert_eq!(OriginationDate::parse_bytes(&leap.to_bytes())?, Some(leap));

    assert!(matches!(
        OriginationDate::new(2025, 2, 29),
        Err(BextTimeRefError::InvalidOriginationDate { .. })
    ));
    assert!(matches!(
        OriginationDate::parse_bytes(b"2024/02/29"),
        Err(BextTimeRefError::InvalidOriginationDate { .. })
    ));

    let time = OriginationTime::new(23, 59, 59)?;
    assert_eq!(time.seconds_since_midnight(), 86399);
    assert_eq!(time.format_hms(), "23:59:59");
    assert_eq!(OriginationTime::parse_bytes(&time.to_bytes())?, Some(time));
    assert!(matches!(
        OriginationTime::new(24, 0, 0),
        Err(BextTimeRefError::InvalidOriginationTime { .. })
    ));
    Ok(())
}

#[test]
fn time_reference_and_smpte_timecode_alignment() -> Result<(), BextTimeRefError> {
    let ref_1h_48k = TimeReference64 {
        samples: 48_000 * 3600,
    };
    let tc_25 = time_reference_to_timecode(ref_1h_48k, 48_000, TimecodeFrameRate::Fps25)?;
    assert_eq!(tc_25.timecode.format_tc(), "01:00:00:00");
    assert!(tc_25.is_exact_frame_boundary);
    assert_eq!(tc_25.sample_residual, 0);

    let back = timecode_to_time_reference(tc_25.timecode, 48_000, TimecodeFrameRate::Fps25)?;
    assert_eq!(back, ref_1h_48k);

    let with_residual = TimeReference64 {
        samples: 48_000 * 3600 + 123,
    };
    let aligned = time_reference_to_timecode(with_residual, 48_000, TimecodeFrameRate::Fps25)?;
    assert!(!aligned.is_exact_frame_boundary);
    assert_eq!(aligned.sample_residual, 123);

    let df_valid = SmpteTimecode::new(0, 1, 0, 2, TimecodeFrameRate::Fps2997Df)?;
    assert_eq!(df_valid.format_tc(), "00:01:00;02");
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 0, TimecodeFrameRate::Fps2997Df),
        Err(BextTimeRefError::InvalidTimecode { .. })
    ));
    let df_10min = SmpteTimecode::new(0, 10, 0, 0, TimecodeFrameRate::Fps2997Df)?;
    let frame_idx = df_10min.to_frame_count(TimecodeFrameRate::Fps2997Df)?;
    let roundtrip = SmpteTimecode::from_frame_count(frame_idx, TimecodeFrameRate::Fps2997Df)?;
    assert_eq!(roundtrip, df_10min);

    let large = TimeReference64::from_parts(u32::MAX, 5);
    assert_eq!(large.low(), u32::MAX);
    assert_eq!(large.high(), 5);
    assert!(large.to_seconds(48_000)? > 100_000.0);
    assert!(large.to_nanos(48_000)? > 0);
    assert!(matches!(
        large.to_seconds(0),
        Err(BextTimeRefError::InvalidSampleRate { sample_rate_hz: 0 })
    ));
    Ok(())
}

#[test]
fn version_umid_loudness_and_reserved_diagnostics() -> Result<(), BextTimeRefError> {
    let mut v0_meta = BextMetadata {
        description: "Legacy".to_string(),
        originator: "DAW".to_string(),
        originator_reference: "R0".to_string(),
        origination_date: None,
        origination_time: None,
        time_reference: TimeReference64 { samples: 0 },
        version: BextVersion::V0,
        umid: BextUmid::empty(),
        loudness: BextLoudness::unset(),
        coding_history: String::new(),
    };
    let v0_bytes = v0_meta.encode_payload()?;
    let decoded_v0 = BextMetadata::decode_payload(&v0_bytes)?;
    assert_eq!(decoded_v0.version, BextVersion::V0);
    assert_eq!(decoded_v0.umid.status(), UmidStatus::Empty);

    let mut bad_umid = [0u8; 64];
    bad_umid[0] = 0x06;
    v0_meta.umid = BextUmid::from_slice(&bad_umid)?;
    assert!(matches!(
        v0_meta.encode_payload(),
        Err(BextTimeRefError::UmidDisallowedInV0)
    ));

    let mut bad_loudness = build_sample_v2_meta()?;
    bad_loudness.loudness.loudness_value = Some(100);
    assert!(matches!(
        bad_loudness.encode_payload(),
        Err(BextTimeRefError::LoudnessOutOfRange {
            field: "LoudnessValue",
            ..
        })
    ));

    let mut reserved_dirty = build_sample_v2_meta()?.encode_payload()?;
    reserved_dirty[422] = 0x01;
    assert!(matches!(
        BextMetadata::decode_payload(&reserved_dirty),
        Err(BextTimeRefError::NonZeroReservedByte {
            offset: 0,
            value: 0x01
        })
    ));
    let relaxed = BextValidationOptions {
        strict_reserved_zero: false,
        strict_ascii_strings: true,
        validate_coding_history: true,
    };
    assert!(BextMetadata::decode_payload_with_options(&reserved_dirty, relaxed).is_ok());
    Ok(())
}

#[test]
fn audit_report_and_deterministic_digest() -> Result<(), BextTimeRefError> {
    let mut meta = build_sample_v2_meta()?;
    meta.origination_date = None;
    meta.loudness = BextLoudness::unset();
    let payload = meta.encode_payload()?;

    let report_a = audit_bext_payload(&payload, BextValidationOptions::default());
    let report_b = audit_bext_payload(&payload, BextValidationOptions::default());
    assert!(report_a.is_valid());
    assert_eq!(report_a.version, Some(BextVersion::V2));
    assert_eq!(report_a.digest_fnv1a64, report_b.digest_fnv1a64);
    assert_eq!(report_a.digest_fnv1a64, fnv1a_64(&payload));
    assert!(report_a.warnings.len() >= 2);
    assert_eq!(
        report_a.field_lengths.get("payload_total"),
        Some(&payload.len())
    );

    let short_report = audit_bext_payload(&[0u8; 16], BextValidationOptions::default());
    assert!(!short_report.is_valid());
    assert!(short_report.errors.len() == 1);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let samples = [
        BextTimeRefError::PayloadTooShort {
            actual: 10,
            expected_min: 602,
        },
        BextTimeRefError::UmidDisallowedInV0,
        BextTimeRefError::UnsupportedVersion { version: 9 },
        BextTimeRefError::InvalidSampleRate { sample_rate_hz: 0 },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
