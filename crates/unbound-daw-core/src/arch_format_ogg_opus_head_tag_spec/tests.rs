use super::*;

fn build_stereo_family0(version: u8, pre_skip: u16, sample_rate: u32, gain_q7_8: i16) -> Vec<u8> {
    let mut buf = Vec::with_capacity(19);
    buf.extend_from_slice(b"OpusHead");
    buf.push(version);
    buf.push(2);
    buf.extend_from_slice(&pre_skip.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&gain_q7_8.to_le_bytes());
    buf.push(0);
    buf
}

fn build_surround_5_1_family1(mapping: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(21 + mapping.len());
    buf.extend_from_slice(b"OpusHead");
    buf.push(1);
    buf.push(6);
    buf.extend_from_slice(&3840_u16.to_le_bytes());
    buf.extend_from_slice(&48_000_u32.to_le_bytes());
    buf.extend_from_slice(&0_i16.to_le_bytes());
    buf.push(1);
    buf.push(4);
    buf.push(2);
    buf.extend_from_slice(mapping);
    buf
}

#[test]
fn parse_valid_stereo_family0_and_report() {
    let raw = build_stereo_family0(1, 3840, 48_000, 1536);
    let head = match parse_opus_head(&raw) {
        Ok(h) => h,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(head.version, 1);
    assert_eq!(head.channel_count, 2);
    assert_eq!(head.pre_skip, 3840);
    assert_eq!(head.input_sample_rate, 48_000);
    assert_eq!(head.output_gain_q7_8, 1536);
    assert_eq!(head.mapping_family, 0);
    assert!(head.mapping_table.is_none());

    let report = match validate_opus_head(&head, OpusHeadPolicy::default()) {
        Ok(r) => r,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(report.version_class, OpusVersionClass::CanonicalV1);
    assert_eq!(
        report.mapping_family_class,
        OpusChannelMappingFamily::RtpStereoOrMono
    );
    assert!((report.pre_skip_ms - 80.0).abs() < 1e-9);
    assert!(report.is_pre_skip_recommended_min);
    assert!((report.output_gain_db - 6.0).abs() < 1e-9);
    assert!(report.output_gain_linear > 1.99 && report.output_gain_linear < 2.00);
    assert_eq!(report.decoded_stream_channels, 2);
    assert_eq!(report.silent_channel_count, 0);
    assert_eq!(report.used_stream_indices.len(), 2);
}

#[test]
fn roundtrip_encode_and_parse_family1() {
    let raw = build_surround_5_1_family1(&[0, 4, 1, 2, 3, 5]);
    let head = match parse_opus_head(&raw) {
        Ok(h) => h,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    let encoded = match encode_opus_head(&head, OpusHeadPolicy::default()) {
        Ok(b) => b,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(encoded, raw);
    let report = match validate_opus_head(&head, OpusHeadPolicy::default()) {
        Ok(r) => r,
        Err(err) => return assert_eq!(format!("{err}"), ""),
    };
    assert_eq!(report.decoded_stream_channels, 6);
    assert_eq!(report.stream_to_output_channels.get(&4), Some(&vec![1_u8]));
}

#[test]
fn reject_short_header_and_bad_magic() {
    let short_err = parse_opus_head(b"OpusHead");
    assert!(matches!(
        short_err,
        Err(OpusHeadError::HeaderTooShort {
            actual: 8,
            minimum: 19
        })
    ));
    let mut bad = build_stereo_family0(1, 312, 48_000, 0);
    bad[0] = b'X';
    assert!(matches!(
        parse_opus_head(&bad),
        Err(OpusHeadError::InvalidMagic { .. })
    ));
}

#[test]
fn version_classification_and_strict_mode() {
    assert_eq!(classify_version(0), OpusVersionClass::InvalidZero);
    assert_eq!(classify_version(1), OpusVersionClass::CanonicalV1);
    assert_eq!(
        classify_version(15),
        OpusVersionClass::CompatibleMinor {
            major: 0,
            minor: 15
        }
    );
    assert_eq!(
        classify_version(16),
        OpusVersionClass::UnsupportedMajor { major: 1, minor: 0 }
    );

    let v0 = build_stereo_family0(0, 312, 48_000, 0);
    assert_eq!(parse_opus_head(&v0), Err(OpusHeadError::InvalidVersionZero));

    let v2 = build_stereo_family0(2, 312, 48_000, 0);
    assert!(parse_opus_head(&v2).is_ok());
    let strict = OpusHeadPolicy {
        require_exact_version_one: true,
        ..OpusHeadPolicy::default()
    };
    assert_eq!(
        parse_opus_head_with_policy(&v2, strict),
        Err(OpusHeadError::NonCanonicalVersionRejected { version: 2 })
    );

    let v16 = build_stereo_family0(16, 312, 48_000, 0);
    assert!(matches!(
        parse_opus_head(&v16),
        Err(OpusHeadError::UnsupportedMajorVersion {
            version: 16,
            major: 1,
            minor: 0
        })
    ));
}

#[test]
fn reject_invalid_channel_counts_and_trailing_bytes() {
    let mut zero_ch = build_stereo_family0(1, 312, 48_000, 0);
    zero_ch[9] = 0;
    assert_eq!(
        parse_opus_head(&zero_ch),
        Err(OpusHeadError::ZeroChannelCount)
    );

    let mut family0_three_ch = build_stereo_family0(1, 312, 48_000, 0);
    family0_three_ch[9] = 3;
    assert_eq!(
        parse_opus_head(&family0_three_ch),
        Err(OpusHeadError::InvalidFamilyZeroChannelCount { channel_count: 3 })
    );

    let mut extra = build_stereo_family0(1, 312, 48_000, 0);
    extra.push(0);
    assert_eq!(
        parse_opus_head(&extra),
        Err(OpusHeadError::UnexpectedTrailingBytes {
            expected: 19,
            actual: 20
        })
    );
    let lenient = OpusHeadPolicy {
        require_exact_header_length: false,
        ..OpusHeadPolicy::default()
    };
    assert!(parse_opus_head_with_policy(&extra, lenient).is_ok());
}

#[test]
fn reject_invalid_mapping_table_variants() {
    let mut oob = build_surround_5_1_family1(&[0, 1, 2, 3, 4, 6]);
    assert_eq!(
        parse_opus_head(&oob),
        Err(OpusHeadError::InvalidChannelMappingIndex {
            output_channel: 5,
            stream_index: 6,
            decoded_channels: 6
        })
    );

    oob[19] = 0;
    assert_eq!(parse_opus_head(&oob), Err(OpusHeadError::ZeroStreamCount));

    oob[19] = 2;
    oob[20] = 3;
    assert_eq!(
        parse_opus_head(&oob),
        Err(OpusHeadError::CoupledExceedsStreams {
            coupled_count: 3,
            stream_count: 2
        })
    );

    let silent = build_surround_5_1_family1(&[0, 4, 1, 2, 3, 255]);
    assert!(parse_opus_head(&silent).is_ok());
    let no_silent = OpusHeadPolicy {
        allow_silent_channels: false,
        ..OpusHeadPolicy::default()
    };
    assert_eq!(
        parse_opus_head_with_policy(&silent, no_silent),
        Err(OpusHeadError::SilentChannelDisallowed { output_channel: 5 })
    );
}

#[test]
fn q7_8_conversion_and_policy_limits() {
    assert_eq!(db_to_q7_8(0.0), Ok(0));
    assert_eq!(db_to_q7_8(-3.0), Ok(-768));
    assert_eq!(db_to_q7_8(f64::NAN), Err(OpusHeadError::NonFiniteGainDb));
    assert!(matches!(
        db_to_q7_8(130.0),
        Err(OpusHeadError::GainDbOutOfRange { .. })
    ));

    let raw = build_stereo_family0(1, 5000, 48_000, -1024);
    let limited = OpusHeadPolicy {
        max_pre_skip_samples: Some(3840),
        max_abs_output_gain_q7_8: Some(512),
        ..OpusHeadPolicy::default()
    };
    assert_eq!(
        parse_opus_head_with_policy(&raw, limited),
        Err(OpusHeadError::PreSkipExceedsLimit {
            pre_skip: 5000,
            max_allowed: 3840
        })
    );

    let gain_limited = OpusHeadPolicy {
        max_pre_skip_samples: Some(6000),
        max_abs_output_gain_q7_8: Some(512),
        ..OpusHeadPolicy::default()
    };
    assert_eq!(
        parse_opus_head_with_policy(&raw, gain_limited),
        Err(OpusHeadError::OutputGainExceedsLimit {
            output_gain_q7_8: -1024,
            max_abs_allowed: 512
        })
    );
}

#[test]
fn reserved_family_and_discrete_family255() {
    let mut discrete = Vec::new();
    discrete.extend_from_slice(b"OpusHead");
    discrete.push(1);
    discrete.push(10);
    discrete.extend_from_slice(&312_u16.to_le_bytes());
    discrete.extend_from_slice(&48_000_u32.to_le_bytes());
    discrete.extend_from_slice(&0_i16.to_le_bytes());
    discrete.push(255);
    discrete.push(10);
    discrete.push(0);
    discrete.extend_from_slice(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let parsed = parse_opus_head(&discrete);
    assert!(parsed.is_ok());

    let mut reserved = discrete.clone();
    reserved[18] = 2;
    assert_eq!(
        parse_opus_head(&reserved),
        Err(OpusHeadError::ReservedMappingFamilyRejected { mapping_family: 2 })
    );
    let allow_reserved = OpusHeadPolicy {
        allow_reserved_mapping_family: true,
        ..OpusHeadPolicy::default()
    };
    assert!(parse_opus_head_with_policy(&reserved, allow_reserved).is_ok());
}

#[test]
fn batch_validation_collects_reports_and_errors() {
    let ok = build_stereo_family0(1, 3840, 48_000, 0);
    let bad = build_stereo_family0(0, 312, 48_000, 0);
    let inputs: [&[u8]; 2] = [&ok, &bad];
    let (reports, errors) = validate_header_batch(&inputs, OpusHeadPolicy::default());
    assert_eq!(reports.len(), 1);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors.get(&1), Some(&OpusHeadError::InvalidVersionZero));
    assert!(format!("{}", OpusHeadError::InvalidVersionZero).contains("版本号"));
}
