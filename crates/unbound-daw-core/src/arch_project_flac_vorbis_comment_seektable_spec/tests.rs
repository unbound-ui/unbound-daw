use super::{
    FlacSpecError, FlacStreamInfo, IsrcCode, Md5IntegrityStatus, MetadataBlockHeader,
    MetadataBlockType, SeekLookupResult, SeekPoint, SeekTable, VorbisCommentBlock,
    audit_flac_asset, compute_md5, flac_stream_marker, format_md5_hex, parse_flac_metadata_stream,
    parse_md5_hex, seekpoint_placeholder_sample, verify_md5_integrity,
};

fn sample_stream_info(md5_signature: [u8; 16]) -> FlacStreamInfo {
    FlacStreamInfo {
        min_block_size: 4096,
        max_block_size: 4096,
        min_frame_size: 1200,
        max_frame_size: 14500,
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 24,
        total_samples: 480_000,
        md5_signature,
    }
}

fn append_block(out: &mut Vec<u8>, is_last: bool, block_type: MetadataBlockType, payload: &[u8]) {
    let header = MetadataBlockHeader {
        is_last,
        block_type,
        payload_length: payload.len() as u32,
    };
    let encoded = match header.encode_bytes() {
        Ok(b) => b,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            [0u8; 4]
        }
    };
    out.extend_from_slice(&encoded);
    out.extend_from_slice(payload);
}

#[test]
fn streaminfo_roundtrip_and_constraint_validation() {
    let pcm = b"unbound-daw-flac-pcm-fixture";
    let md5 = compute_md5(pcm);
    let info = sample_stream_info(md5);

    let encoded = match info.encode_bytes() {
        Ok(bytes) => bytes,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(encoded.len(), 34);

    let decoded = match FlacStreamInfo::parse_bytes(&encoded) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(decoded, info);
    assert!(decoded.is_fixed_block_size());
    assert!(decoded.has_md5_signature());
    assert_eq!(decoded.duration_ms(), Some(10_000));

    let mut bad_block_small = info;
    bad_block_small.min_block_size = 8;
    assert!(matches!(
        bad_block_small.validate(),
        Err(FlacSpecError::StreamInfoBlockSizeTooSmall { actual: 8, .. })
    ));

    let mut bad_block_order = info;
    bad_block_order.min_block_size = 8192;
    bad_block_order.max_block_size = 4096;
    assert!(matches!(
        bad_block_order.validate(),
        Err(FlacSpecError::StreamInfoBlockSizeOrderInvalid { .. })
    ));

    let mut bad_sr = info;
    bad_sr.sample_rate_hz = 0;
    assert!(matches!(
        bad_sr.validate(),
        Err(FlacSpecError::StreamInfoInvalidSampleRate { sample_rate_hz: 0 })
    ));

    let mut bad_ch = info;
    bad_ch.channels = 9;
    assert!(matches!(
        bad_ch.validate(),
        Err(FlacSpecError::StreamInfoInvalidChannels { channels: 9 })
    ));

    let mut bad_bps = info;
    bad_bps.bits_per_sample = 3;
    assert!(matches!(
        bad_bps.validate(),
        Err(FlacSpecError::StreamInfoInvalidBitsPerSample { bits_per_sample: 3 })
    ));

    let mut bad_total = info;
    bad_total.total_samples = 0x0010_0000_0000;
    assert!(matches!(
        bad_total.validate(),
        Err(FlacSpecError::StreamInfoTotalSamplesOverflow { .. })
    ));
}

#[test]
fn seektable_monotonic_validation_placeholders_and_binary_search() {
    let points = vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 48_000,
            stream_offset: 92_160,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 96_000,
            stream_offset: 185_344,
            frame_samples: 4096,
        },
        SeekPoint::placeholder(),
        SeekPoint::placeholder(),
    ];

    let table = match SeekTable::from_points(points) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(table.valid_count(), 3);
    assert_eq!(table.placeholder_count(), 2);
    assert_eq!(seekpoint_placeholder_sample(), 0xFFFF_FFFF_FFFF_FFFF);

    let encoded = table.encode_bytes();
    assert_eq!(encoded.len(), 5 * 18);
    let reparsed = match SeekTable::parse_bytes(&encoded) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(reparsed, table);

    assert_eq!(
        table.locate_sample(48_000),
        SeekLookupResult::ExactMatch {
            index: 1,
            point: SeekPoint {
                sample_number: 48_000,
                stream_offset: 92_160,
                frame_samples: 4096,
            },
        }
    );
    assert_eq!(
        table.locate_sample(60_000),
        SeekLookupResult::PrecedingPoint {
            index: 1,
            point: SeekPoint {
                sample_number: 48_000,
                stream_offset: 92_160,
                frame_samples: 4096,
            },
            delta_samples: 12_000,
        }
    );
    assert_eq!(
        table.locate_sample(200_000),
        SeekLookupResult::PrecedingPoint {
            index: 2,
            point: SeekPoint {
                sample_number: 96_000,
                stream_offset: 185_344,
                frame_samples: 4096,
            },
            delta_samples: 104_000,
        }
    );

    let compacted = table.compact_without_placeholders();
    assert_eq!(compacted.valid_count(), 3);
    assert_eq!(compacted.placeholder_count(), 0);

    let bad_after_placeholder = SeekTable::from_points(vec![
        SeekPoint::placeholder(),
        SeekPoint {
            sample_number: 1024,
            stream_offset: 100,
            frame_samples: 1024,
        },
    ]);
    assert!(matches!(
        bad_after_placeholder,
        Err(FlacSpecError::SeekPointAfterPlaceholder { index: 1, .. })
    ));

    let bad_non_monotonic = SeekTable::from_points(vec![
        SeekPoint {
            sample_number: 4096,
            stream_offset: 1000,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 2000,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        bad_non_monotonic,
        Err(FlacSpecError::SeekTableNotStrictlyIncreasing { index: 1, .. })
    ));

    let bad_offset = SeekTable::from_points(vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 5000,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 4096,
            stream_offset: 4000,
            frame_samples: 4096,
        },
    ]);
    assert!(matches!(
        bad_offset,
        Err(FlacSpecError::SeekTableOffsetRegression { index: 1, .. })
    ));
}

#[test]
fn vorbis_comment_case_insensitive_replaygain_and_isrc_extraction() {
    let mut vc = VorbisCommentBlock::new("Unbound-DAW FLAC Encoder 1.0");
    assert!(vc.add_tag("title", "夜色序曲（母带版）").is_ok());
    assert!(vc.add_tag("Artist", "星海乐团").is_ok());
    assert!(vc.add_tag("ARTIST", "特邀弦乐组").is_ok());
    assert!(vc.add_tag("replaygain_track_gain", "-6.42 dB").is_ok());
    assert!(vc.add_tag("ReplayGain_Track_Peak", "0.988547").is_ok());
    assert!(vc.add_tag("REPLAYGAIN_ALBUM_GAIN", "+1.25 DB").is_ok());
    assert!(vc.add_tag("replaygain_album_peak", "0.995120").is_ok());
    assert!(
        vc.add_tag("replaygain_reference_loudness", "89.0 dB")
            .is_ok()
    );
    assert!(vc.add_tag("isrc", "cn-a01-27-00123").is_ok());

    let encoded = match vc.encode_bytes() {
        Ok(b) => b,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let decoded = match VorbisCommentBlock::parse_bytes(&encoded) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(decoded.vendor, "Unbound-DAW FLAC Encoder 1.0");
    assert_eq!(decoded.get_first("TITLE"), Some("夜色序曲（母带版）"));
    assert_eq!(
        decoded.get_all("artist"),
        &["星海乐团".to_string(), "特邀弦乐组".to_string()]
    );

    let rg = match decoded.extract_replay_gain() {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(rg.track_gain_db, Some(-6.42));
    assert_eq!(rg.track_peak, Some(0.988547));
    assert_eq!(rg.album_gain_db, Some(1.25));
    assert_eq!(rg.album_peak, Some(0.99512));
    assert_eq!(rg.reference_loudness_db, Some(89.0));

    let isrcs = match decoded.extract_isrc_tags() {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(isrcs.len(), 1);
    assert_eq!(isrcs[0].canonical(), "CNA012700123");
    assert_eq!(isrcs[0].formatted_hyphenated(), "CN-A01-27-00123");

    assert!(matches!(
        IsrcCode::parse("12-A01-27-00123"),
        Err(FlacSpecError::InvalidIsrcCode { .. })
    ));
    assert!(matches!(
        vc.add_tag("BAD=KEY", "value"),
        Err(FlacSpecError::VorbisInvalidFieldName { .. })
    ));
}

#[test]
fn md5_rfc1321_vectors_and_integrity_verification() {
    assert_eq!(
        format_md5_hex(&compute_md5(b"")),
        "d41d8cd98f00b204e9800998ecf8427e"
    );
    assert_eq!(
        format_md5_hex(&compute_md5(b"abc")),
        "900150983cd24fb0d6963f7d28e17f72"
    );
    assert_eq!(
        format_md5_hex(&compute_md5(b"message digest")),
        "f96b697d7cb7938d525a2f31aaf161d0"
    );

    let parsed = match parse_md5_hex("900150983cd24fb0d6963f7d28e17f72") {
        Ok(d) => d,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(parsed, compute_md5(b"abc"));

    let info_ok = sample_stream_info(parsed);
    let report_ok = verify_md5_integrity(&info_ok, b"abc");
    assert_eq!(report_ok.status, Md5IntegrityStatus::Verified);
    assert!(report_ok.is_valid(true));

    let report_bad = verify_md5_integrity(&info_ok, b"abd");
    assert!(matches!(
        report_bad.status,
        Md5IntegrityStatus::Mismatch { .. }
    ));
    assert!(!report_bad.is_valid(false));

    let info_unset = sample_stream_info([0u8; 16]);
    let report_unset = verify_md5_integrity(&info_unset, b"abc");
    assert_eq!(report_unset.status, Md5IntegrityStatus::SignatureUnset);
    assert!(report_unset.is_valid(false));
    assert!(!report_unset.is_valid(true));
}

#[test]
fn full_flac_stream_parse_and_audit_pipeline() {
    let pcm = b"\x01\x02\x03\x04\x05\x06\x07\x08";
    let info = sample_stream_info(compute_md5(pcm));
    let info_bytes = match info.encode_bytes() {
        Ok(b) => b,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let seek_table = match SeekTable::from_points(vec![
        SeekPoint {
            sample_number: 0,
            stream_offset: 0,
            frame_samples: 4096,
        },
        SeekPoint {
            sample_number: 240_000,
            stream_offset: 512_000,
            frame_samples: 4096,
        },
        SeekPoint::placeholder(),
    ]) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let seek_bytes = seek_table.encode_bytes();

    let mut vc = VorbisCommentBlock::new("Unbound-DAW");
    assert!(vc.add_tag("REPLAYGAIN_TRACK_GAIN", "-3.50 dB").is_ok());
    assert!(vc.add_tag("ISRC", "US-RC1-76-07839").is_ok());
    let vc_bytes = match vc.encode_bytes() {
        Ok(b) => b,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let mut stream = Vec::new();
    stream.extend_from_slice(&flac_stream_marker());
    append_block(
        &mut stream,
        false,
        MetadataBlockType::StreamInfo,
        &info_bytes,
    );
    append_block(
        &mut stream,
        false,
        MetadataBlockType::SeekTable,
        &seek_bytes,
    );
    append_block(
        &mut stream,
        true,
        MetadataBlockType::VorbisComment,
        &vc_bytes,
    );
    let expected_audio_offset = stream.len();
    stream.extend_from_slice(&[0xFF, 0xF8, 0x69, 0x00]);

    let parsed = match parse_flac_metadata_stream(&stream) {
        Ok(p) => p,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(parsed.audio_frames_offset, expected_audio_offset);
    assert_eq!(
        parsed.block_order,
        vec![
            MetadataBlockType::StreamInfo,
            MetadataBlockType::SeekTable,
            MetadataBlockType::VorbisComment,
        ]
    );

    let report = match audit_flac_asset(&parsed, Some(pcm), true) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(report.seek_point_count, 2);
    assert_eq!(report.placeholder_count, 1);
    assert_eq!(report.isrc_codes.len(), 1);
    assert!(report.replay_gain.is_some());
    assert!(report.summary_text.contains("FLAC 校验通过"));

    let mismatch_err = audit_flac_asset(&parsed, Some(b"corrupted"), true);
    assert!(matches!(
        mismatch_err,
        Err(FlacSpecError::Md5IntegrityFailed {
            signature_unset: false,
            ..
        })
    ));
    if let Err(err) = mismatch_err {
        assert!(err.to_string().contains("完整性校验不匹配"));
    }
}

#[test]
fn seektable_boundary_lookups_and_streaminfo_cross_validation() {
    let empty_table = match SeekTable::from_points(vec![SeekPoint::placeholder()]) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(empty_table.locate_sample(0), SeekLookupResult::EmptyTable);

    let offset_table = match SeekTable::from_points(vec![
        SeekPoint {
            sample_number: 8192,
            stream_offset: 20_000,
            frame_samples: 4096,
        },
        SeekPoint::placeholder(),
    ]) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(
        offset_table.locate_sample(1024),
        SeekLookupResult::BeforeFirstSeekPoint {
            first_point: SeekPoint {
                sample_number: 8192,
                stream_offset: 20_000,
                frame_samples: 4096,
            },
        }
    );

    let info = sample_stream_info([0u8; 16]);
    let bad_frame_table = match SeekTable::from_points(vec![SeekPoint {
        sample_number: 0,
        stream_offset: 0,
        frame_samples: 8192,
    }]) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(matches!(
        bad_frame_table.validate_against_streaminfo(&info),
        Err(FlacSpecError::SeekPointExceedsMaxBlockSize {
            frame_samples: 8192,
            max_block_size: 4096,
            ..
        })
    ));

    let out_of_range_table = match SeekTable::from_points(vec![SeekPoint {
        sample_number: 480_000,
        stream_offset: 900_000,
        frame_samples: 4096,
    }]) {
        Ok(t) => t,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(matches!(
        out_of_range_table.validate_against_streaminfo(&info),
        Err(FlacSpecError::SeekPointOutOfStreamRange {
            sample_number: 480_000,
            total_samples: 480_000,
            ..
        })
    ));
}

#[test]
fn vorbis_comment_and_stream_error_messages_are_chinese() {
    let mut bad_vc = VorbisCommentBlock::new("Encoder");
    assert!(bad_vc.add_tag("REPLAYGAIN_TRACK_PEAK", "-0.5").is_ok());
    let peak_err = bad_vc.extract_replay_gain();
    assert!(matches!(
        peak_err,
        Err(FlacSpecError::InvalidReplayGainValue { .. })
    ));
    if let Err(err) = peak_err {
        assert!(err.to_string().contains("非负有限实数"));
    }

    let mut bad_gain = VorbisCommentBlock::new("Encoder");
    assert!(bad_gain.add_tag("REPLAYGAIN_ALBUM_GAIN", "NaN dB").is_ok());
    assert!(matches!(
        bad_gain.extract_replay_gain(),
        Err(FlacSpecError::InvalidReplayGainValue { .. })
    ));

    let bad_stream = b"OggS\x00\x00\x00\x00";
    let marker_err = parse_flac_metadata_stream(bad_stream);
    assert!(matches!(
        marker_err,
        Err(FlacSpecError::InvalidStreamMarker)
    ));
    if let Err(err) = marker_err {
        assert!(err.to_string().contains("fLaC"));
    }

    let mut wrong_first = Vec::new();
    wrong_first.extend_from_slice(&flac_stream_marker());
    append_block(
        &mut wrong_first,
        true,
        MetadataBlockType::Padding,
        &[0u8; 4],
    );
    assert!(matches!(
        parse_flac_metadata_stream(&wrong_first),
        Err(FlacSpecError::FirstBlockNotStreamInfo {
            actual: MetadataBlockType::Padding
        })
    ));
}
