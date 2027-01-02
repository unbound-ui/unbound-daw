use super::{
    MatroskaOpusHeadError, MatroskaOpusTrackSpec, OpusBoundaryPolicy, OpusChannelMappingFamily,
    OpusChannelMappingTable, OpusHead, audit_matroska_opus_tracks, encode_opus_head,
    is_valid_ambisonics_channel_count, ns_to_samples_48k_checked, parse_opus_head,
    pre_skip_to_codec_delay_ns, pre_skip_to_codec_delay_ns_rounded, validate_codec_delay_ns,
    validate_matroska_opus_track, validate_seek_pre_roll_ns,
};

fn build_family_zero_head(channels: u8, pre_skip: u16, sample_rate: u32, gain: i16) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(19);
    bytes.extend_from_slice(b"OpusHead");
    bytes.push(1);
    bytes.push(channels);
    bytes.extend_from_slice(&pre_skip.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&gain.to_le_bytes());
    bytes.push(0);
    bytes
}

#[test]
fn parse_and_roundtrip_family_zero_stereo() {
    let raw = build_family_zero_head(2, 312, 48_000, -256);
    let parsed = parse_opus_head(&raw);
    assert!(parsed.is_ok());
    let Ok(head) = parsed else {
        return;
    };
    assert_eq!(head.version, 1);
    assert_eq!(head.channel_count, 2);
    assert_eq!(head.pre_skip, 312);
    assert_eq!(head.input_sample_rate, 48_000);
    assert_eq!(head.output_gain_q7_8, -256);
    assert_eq!(head.mapping_family, OpusChannelMappingFamily::RtpMonoStereo);
    assert_eq!(head.mapping_table, None);

    let reencoded = encode_opus_head(&head);
    assert_eq!(reencoded, Ok(raw));
}

#[test]
fn parse_vorbis_surround_5_1_with_silent_channel() {
    let head = OpusHead {
        version: 1,
        channel_count: 6,
        pre_skip: 3840,
        input_sample_rate: 48_000,
        output_gain_q7_8: 0,
        mapping_family: OpusChannelMappingFamily::VorbisSurround,
        mapping_table: Some(OpusChannelMappingTable {
            stream_count: 4,
            coupled_count: 2,
            channel_mapping: vec![0, 4, 1, 2, 3, 255],
        }),
    };
    let encoded = encode_opus_head(&head);
    assert!(encoded.is_ok());
    let Ok(bytes) = encoded else {
        return;
    };
    assert_eq!(bytes.len(), 27);
    let parsed = parse_opus_head(&bytes);
    assert_eq!(parsed, Ok(head));
}

#[test]
fn ambisonics_channel_count_rules() {
    assert!(is_valid_ambisonics_channel_count(1));
    assert!(is_valid_ambisonics_channel_count(3));
    assert!(is_valid_ambisonics_channel_count(4));
    assert!(is_valid_ambisonics_channel_count(6));
    assert!(is_valid_ambisonics_channel_count(9));
    assert!(is_valid_ambisonics_channel_count(11));
    assert!(is_valid_ambisonics_channel_count(16));
    assert!(is_valid_ambisonics_channel_count(18));
    assert!(!is_valid_ambisonics_channel_count(0));
    assert!(!is_valid_ambisonics_channel_count(2));
    assert!(!is_valid_ambisonics_channel_count(5));
    assert!(!is_valid_ambisonics_channel_count(7));
}

#[test]
fn reject_short_magic_version_and_channel_errors() {
    assert_eq!(
        parse_opus_head(&[0u8; 10]),
        Err(MatroskaOpusHeadError::BufferTooShort {
            actual: 10,
            minimum: 19,
        })
    );

    let mut bad_magic = build_family_zero_head(2, 312, 48_000, 0);
    bad_magic[0] = b'X';
    assert!(matches!(
        parse_opus_head(&bad_magic),
        Err(MatroskaOpusHeadError::InvalidMagic { .. })
    ));

    let mut bad_version = build_family_zero_head(2, 312, 48_000, 0);
    bad_version[8] = 0x10;
    assert_eq!(
        parse_opus_head(&bad_version),
        Err(MatroskaOpusHeadError::UnsupportedMajorVersion {
            version: 0x10,
            major: 1,
        })
    );

    let zero_ch = build_family_zero_head(0, 312, 48_000, 0);
    assert_eq!(
        parse_opus_head(&zero_ch),
        Err(MatroskaOpusHeadError::ZeroChannelCount)
    );

    let three_ch = build_family_zero_head(3, 312, 48_000, 0);
    assert_eq!(
        parse_opus_head(&three_ch),
        Err(MatroskaOpusHeadError::InvalidFamilyChannelCount {
            family: 0,
            channel_count: 3,
        })
    );
}

#[test]
fn reject_invalid_family_zero_trailing_bytes_and_extended_table() {
    let mut extra = build_family_zero_head(2, 312, 48_000, 0);
    extra.push(0);
    assert_eq!(
        parse_opus_head(&extra),
        Err(MatroskaOpusHeadError::InvalidFamilyZeroLength {
            actual: 20,
            expected: 19,
        })
    );

    let mut bad_idx = vec![0u8; 23];
    bad_idx[0..8].copy_from_slice(b"OpusHead");
    bad_idx[8] = 1;
    bad_idx[9] = 2;
    bad_idx[18] = 1;
    bad_idx[19] = 1;
    bad_idx[20] = 1;
    bad_idx[21] = 0;
    bad_idx[22] = 2;
    assert_eq!(
        parse_opus_head(&bad_idx),
        Err(MatroskaOpusHeadError::InvalidChannelMappingIndex {
            position: 1,
            value: 2,
            limit: 2,
        })
    );
}

#[test]
fn codec_delay_and_seek_pre_roll_nanosecond_boundaries() {
    assert_eq!(pre_skip_to_codec_delay_ns(312), 6_500_000);
    assert_eq!(pre_skip_to_codec_delay_ns_rounded(312), 6_500_000);
    assert_eq!(pre_skip_to_codec_delay_ns(3840), 80_000_000);
    assert_eq!(ns_to_samples_48k_checked(80_000_000), Ok(3840));
    assert_eq!(
        ns_to_samples_48k_checked(u64::MAX),
        Ok(((u64::MAX as u128) * 48_000 / 1_000_000_000) as u64)
    );

    let policy = OpusBoundaryPolicy::default();
    assert_eq!(
        validate_codec_delay_ns(312, 6_500_000, &policy),
        Ok((6_500_000, 0))
    );
    assert!(matches!(
        validate_codec_delay_ns(312, 7_000_000, &policy),
        Err(MatroskaOpusHeadError::CodecDelayMismatch { .. })
    ));
    assert!(matches!(
        validate_codec_delay_ns(312, 2_000_000_000, &policy),
        Err(MatroskaOpusHeadError::CodecDelayExceedsMax { .. })
    ));

    assert_eq!(validate_seek_pre_roll_ns(80_000_000, &policy), Ok(3840));
    assert!(matches!(
        validate_seek_pre_roll_ns(79_999_999, &policy),
        Err(MatroskaOpusHeadError::SeekPreRollTooSmall { .. })
    ));
    assert!(matches!(
        validate_seek_pre_roll_ns(500_000_001, &policy),
        Err(MatroskaOpusHeadError::SeekPreRollExceedsMax { .. })
    ));
}

#[test]
fn validate_and_audit_multiple_tracks() {
    let policy = OpusBoundaryPolicy::default();
    let track1 = MatroskaOpusTrackSpec {
        track_number: 1,
        codec_private: build_family_zero_head(2, 312, 48_000, 0),
        codec_delay_ns: 6_500_000,
        seek_pre_roll_ns: 80_000_000,
    };

    let surround_head = OpusHead {
        version: 1,
        channel_count: 6,
        pre_skip: 3840,
        input_sample_rate: 0,
        output_gain_q7_8: 128,
        mapping_family: OpusChannelMappingFamily::VorbisSurround,
        mapping_table: Some(OpusChannelMappingTable {
            stream_count: 4,
            coupled_count: 2,
            channel_mapping: vec![0, 4, 1, 2, 3, 255],
        }),
    };
    let encoded_surround = encode_opus_head(&surround_head);
    assert!(encoded_surround.is_ok());
    let Ok(surround_bytes) = encoded_surround else {
        return;
    };

    let track2 = MatroskaOpusTrackSpec {
        track_number: 2,
        codec_private: surround_bytes,
        codec_delay_ns: 80_000_000,
        seek_pre_roll_ns: 120_000_000,
    };

    let validated = validate_matroska_opus_track(&track2, &policy);
    assert!(validated.is_ok());
    let Ok(vt) = validated else {
        return;
    };
    assert_eq!(vt.active_channel_count, 5);
    assert_eq!(vt.silent_channel_count, 1);
    assert_eq!(vt.seek_pre_roll_samples_48k, 5760);

    let audit = audit_matroska_opus_tracks(&[track1.clone(), track2], &policy);
    assert!(audit.is_ok());
    let Ok(summary) = audit else {
        return;
    };
    assert_eq!(summary.track_count, 2);
    assert_eq!(summary.max_pre_skip, 3840);
    assert_eq!(summary.max_codec_delay_ns, 80_000_000);
    assert_eq!(summary.max_seek_pre_roll_ns, 120_000_000);
    assert_eq!(summary.family_counts.get(&0), Some(&1));
    assert_eq!(summary.family_counts.get(&1), Some(&1));

    let dup = audit_matroska_opus_tracks(&[track1.clone(), track1], &policy);
    assert_eq!(
        dup,
        Err(MatroskaOpusHeadError::DuplicateTrackNumber { track_number: 1 })
    );
}
