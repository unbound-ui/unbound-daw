use super::*;

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "数值偏差超出容差：actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn opus_head_family_zero_mono_and_stereo_roundtrip() -> Result<(), String> {
    assert_eq!(&opus_head_magic(), b"OpusHead");
    assert_eq!(&opus_tags_magic(), b"OpusTags");
    assert_eq!(opus_decode_sample_rate_hz(), 48_000);
    assert_eq!(opus_recommended_pre_skip_samples(), 3840);
    assert_approx(r128_reference_lufs(), -23.0, 1e-12);

    let mono = OpusHead::new_rtp(1, 312, 48_000, 0).map_err(|err| err.to_string())?;
    assert!(mono.is_canonical_v1());
    assert_eq!(mono.major_version(), 0);
    assert_eq!(mono.minor_version(), 1);
    assert_eq!(mono.stream_count(), 1);
    assert_eq!(mono.coupled_count(), 0);
    assert_eq!(mono.decoded_channel_count(), 1);
    assert_eq!(mono.effective_channel_mapping(), vec![0]);
    assert_eq!(mono.packet_byte_len(), 19);

    let mono_bytes = mono.encode().map_err(|err| err.to_string())?;
    assert_eq!(mono_bytes.len(), 19);
    assert_eq!(&mono_bytes[0..8], b"OpusHead");
    let mono_decoded = OpusHead::decode(&mono_bytes).map_err(|err| err.to_string())?;
    assert_eq!(mono_decoded, mono);

    let gain_q7_8 = db_to_q7_8(-3.5).map_err(|err| err.to_string())?;
    let stereo = OpusHead::new_rtp(2, 3840, 44_100, gain_q7_8).map_err(|err| err.to_string())?;
    assert_eq!(stereo.stream_count(), 1);
    assert_eq!(stereo.coupled_count(), 1);
    assert_eq!(stereo.decoded_channel_count(), 2);
    assert_eq!(stereo.effective_channel_mapping(), vec![0, 1]);
    assert_approx(stereo.pre_skip_duration_ms(), 80.0, 1e-9);
    let scaled_44100 = stereo
        .pre_skip_scaled_samples(44_100)
        .map_err(|err| err.to_string())?;
    assert_eq!(scaled_44100, 3528);
    assert_approx(stereo.output_gain_db(), -3.5, 1e-9);
    assert_approx(
        stereo.output_gain_linear(),
        10.0_f64.powf(-3.5 / 20.0),
        1e-9,
    );

    let stereo_bytes = stereo.encode().map_err(|err| err.to_string())?;
    assert_eq!(stereo_bytes.len(), 19);
    let stereo_decoded = OpusHead::decode(&stereo_bytes).map_err(|err| err.to_string())?;
    assert_eq!(stereo_decoded, stereo);

    let err_zero_sr = stereo.pre_skip_scaled_samples(0);
    assert_eq!(
        err_zero_sr,
        Err(OpusPacketError::InvalidSampleRateForPreSkip { sample_rate_hz: 0 })
    );
    Ok(())
}

#[test]
fn opus_head_family_one_vorbis_surround_all_layouts_roundtrip() -> Result<(), String> {
    let expected_roles = [
        VorbisChannelRole::Mono,
        VorbisChannelRole::FrontLeft,
        VorbisChannelRole::FrontCenter,
        VorbisChannelRole::FrontRight,
        VorbisChannelRole::RearLeft,
        VorbisChannelRole::RearRight,
        VorbisChannelRole::SideLeft,
        VorbisChannelRole::SideRight,
        VorbisChannelRole::RearCenter,
        VorbisChannelRole::Lfe,
    ];
    for role in expected_roles {
        assert!(!role.label_zh().is_empty());
    }

    for channels in 1u8..=8u8 {
        let layout = vorbis_channel_layout(channels).map_err(|err| err.to_string())?;
        assert_eq!(layout.len(), usize::from(channels));

        let head = OpusHead::new_vorbis_surround(channels, 3840, 48_000, 256)
            .map_err(|err| err.to_string())?;
        assert_eq!(
            head.mapping_family,
            OpusChannelMappingFamily::VorbisSurround
        );
        assert_eq!(head.packet_byte_len(), 21 + usize::from(channels));
        assert_eq!(
            head.effective_channel_mapping().len(),
            usize::from(channels)
        );

        let encoded = head.encode().map_err(|err| err.to_string())?;
        assert_eq!(encoded.len(), 21 + usize::from(channels));
        let decoded = OpusHead::decode(&encoded).map_err(|err| err.to_string())?;
        assert_eq!(decoded, head);
    }

    let head_51 =
        OpusHead::new_vorbis_surround(6, 3840, 48_000, 0).map_err(|err| err.to_string())?;
    assert_eq!(head_51.stream_count(), 4);
    assert_eq!(head_51.coupled_count(), 2);
    assert_eq!(head_51.decoded_channel_count(), 6);
    assert_eq!(head_51.effective_channel_mapping(), vec![0, 4, 1, 2, 3, 5]);

    assert_eq!(
        vorbis_channel_layout(0),
        Err(OpusPacketError::ZeroChannelCount)
    );
    assert_eq!(
        vorbis_channel_layout(9),
        Err(OpusPacketError::InvalidChannelCountForFamily {
            family: 1,
            channels: 9,
            max_allowed: 8,
        })
    );
    Ok(())
}

#[test]
fn opus_head_family_255_discrete_and_silent_channels_roundtrip() -> Result<(), String> {
    let table = OpusChannelMappingTable::new(6, 2, vec![0, 1, 2, 3, 255, 4, 5, 6, 7, 255])
        .map_err(|err| err.to_string())?;
    assert_eq!(table.decoded_channel_count(), 8);
    assert_eq!(table.silent_channel_count(), 2);

    let head =
        OpusHead::new_discrete(10, 4096, 96_000, -512, table).map_err(|err| err.to_string())?;
    assert_eq!(
        head.mapping_family,
        OpusChannelMappingFamily::UndefinedDiscrete
    );
    assert_eq!(head.packet_byte_len(), 31);
    assert_approx(head.output_gain_db(), -2.0, 1e-9);

    let encoded = head.encode().map_err(|err| err.to_string())?;
    assert_eq!(encoded.len(), 31);
    assert_eq!(encoded[18], 255);
    let decoded = OpusHead::decode(&encoded).map_err(|err| err.to_string())?;
    assert_eq!(decoded, head);

    let mut minor_v3_bytes = encoded.clone();
    minor_v3_bytes[8] = 3;
    let decoded_v3 = OpusHead::decode(&minor_v3_bytes).map_err(|err| err.to_string())?;
    assert_eq!(decoded_v3.major_version(), 0);
    assert_eq!(decoded_v3.minor_version(), 3);
    assert!(!decoded_v3.is_canonical_v1());
    Ok(())
}

#[test]
fn opus_head_validation_and_error_messages_are_chinese() {
    let short_err = OpusHead::decode(&[0u8; 10]);
    assert!(matches!(
        short_err,
        Err(OpusPacketError::OpusHeadTooShort {
            actual: 10,
            min_required: 19
        })
    ));

    let bad_magic = OpusHead::decode(b"BadMagic\x01\x02\x00\x00\x80\xBB\x00\x00\x00\x00\x00");
    assert!(matches!(
        bad_magic,
        Err(OpusPacketError::InvalidOpusHeadMagic { .. })
    ));

    let mut bad_ver = [0u8; 19];
    bad_ver[0..8].copy_from_slice(b"OpusHead");
    bad_ver[8] = 16;
    bad_ver[9] = 2;
    assert_eq!(
        OpusHead::decode(&bad_ver),
        Err(OpusPacketError::UnsupportedOpusVersion { version: 16 })
    );

    let mut zero_ch = [0u8; 19];
    zero_ch[0..8].copy_from_slice(b"OpusHead");
    zero_ch[8] = 1;
    zero_ch[9] = 0;
    assert_eq!(
        OpusHead::decode(&zero_ch),
        Err(OpusPacketError::ZeroChannelCount)
    );

    let mut bad_family = [0u8; 19];
    bad_family[0..8].copy_from_slice(b"OpusHead");
    bad_family[8] = 1;
    bad_family[9] = 2;
    bad_family[18] = 2;
    assert_eq!(
        OpusHead::decode(&bad_family),
        Err(OpusPacketError::UnsupportedMappingFamily { family: 2 })
    );

    let family0_three_ch = OpusHead::new_rtp(3, 3840, 48_000, 0);
    assert_eq!(
        family0_three_ch,
        Err(OpusPacketError::InvalidChannelCountForFamily {
            family: 0,
            channels: 3,
            max_allowed: 2,
        })
    );

    let family0_with_table = OpusHead {
        version: 1,
        channel_count: 2,
        pre_skip: 3840,
        input_sample_rate_hz: 48_000,
        output_gain_q7_8: 0,
        mapping_family: OpusChannelMappingFamily::RtpMonoOrStereo,
        mapping_table: Some(OpusChannelMappingTable {
            stream_count: 1,
            coupled_count: 1,
            channel_mapping: vec![0, 1],
        }),
    };
    assert_eq!(
        family0_with_table.validate(),
        Err(OpusPacketError::UnexpectedMappingTableForFamilyZero)
    );

    let missing_table = OpusHead {
        version: 1,
        channel_count: 6,
        pre_skip: 3840,
        input_sample_rate_hz: 48_000,
        output_gain_q7_8: 0,
        mapping_family: OpusChannelMappingFamily::VorbisSurround,
        mapping_table: None,
    };
    assert_eq!(
        missing_table.validate(),
        Err(OpusPacketError::MissingMappingTable { family: 1 })
    );

    assert_eq!(
        OpusChannelMappingTable::new(0, 0, vec![0]),
        Err(OpusPacketError::ZeroStreamCount)
    );
    assert_eq!(
        OpusChannelMappingTable::new(2, 3, vec![0, 1]),
        Err(OpusPacketError::CoupledCountExceedsStreamCount {
            coupled: 3,
            streams: 2,
        })
    );
    assert_eq!(
        OpusChannelMappingTable::new(130, 126, vec![0]),
        Err(OpusPacketError::DecodedChannelCountOverflow {
            streams: 130,
            coupled: 126,
        })
    );
    assert_eq!(
        OpusChannelMappingTable::new(1, 0, vec![0, 1]),
        Err(OpusPacketError::ChannelMappingIndexOutOfRange {
            output_channel: 1,
            index: 1,
            decoded_channels: 1,
        })
    );

    let len_mismatch_table = OpusChannelMappingTable {
        stream_count: 1,
        coupled_count: 1,
        channel_mapping: vec![0],
    };
    assert_eq!(
        len_mismatch_table.validate(2),
        Err(OpusPacketError::ChannelMappingLengthMismatch {
            expected: 2,
            actual: 1,
        })
    );

    let mut extra_byte = [0u8; 20];
    extra_byte[0..8].copy_from_slice(b"OpusHead");
    extra_byte[8] = 1;
    extra_byte[9] = 2;
    extra_byte[18] = 0;
    assert_eq!(
        OpusHead::decode(&extra_byte),
        Err(OpusPacketError::OpusHeadLengthMismatch {
            expected: 19,
            actual: 20,
        })
    );

    assert_eq!(db_to_q7_8(f64::NAN), Err(OpusPacketError::NonFiniteGainDb));
    assert_eq!(
        db_to_q7_8(f64::INFINITY),
        Err(OpusPacketError::NonFiniteGainDb)
    );
    assert!(matches!(
        db_to_q7_8(130.0),
        Err(OpusPacketError::GainDbOutOfRange { .. })
    ));

    let sample_errors = [
        OpusPacketError::OpusHeadTooShort {
            actual: 4,
            min_required: 19,
        },
        OpusPacketError::InvalidOpusHeadMagic { actual: [0; 8] },
        OpusPacketError::UnsupportedOpusVersion { version: 0 },
        OpusPacketError::ZeroChannelCount,
        OpusPacketError::UnsupportedMappingFamily { family: 2 },
        OpusPacketError::InvalidChannelCountForFamily {
            family: 1,
            channels: 9,
            max_allowed: 8,
        },
        OpusPacketError::UnexpectedMappingTableForFamilyZero,
        OpusPacketError::MissingMappingTable { family: 255 },
        OpusPacketError::OpusHeadLengthMismatch {
            expected: 19,
            actual: 20,
        },
        OpusPacketError::ZeroStreamCount,
        OpusPacketError::CoupledCountExceedsStreamCount {
            coupled: 2,
            streams: 1,
        },
        OpusPacketError::DecodedChannelCountOverflow {
            streams: 200,
            coupled: 100,
        },
        OpusPacketError::ChannelMappingLengthMismatch {
            expected: 2,
            actual: 1,
        },
        OpusPacketError::ChannelMappingIndexOutOfRange {
            output_channel: 0,
            index: 5,
            decoded_channels: 2,
        },
        OpusPacketError::NonFiniteGainDb,
        OpusPacketError::GainDbOutOfRange {
            gain_db: "200.0000".to_string(),
        },
        OpusPacketError::OpusTagsTooShort {
            actual: 8,
            min_required: 16,
        },
        OpusPacketError::InvalidOpusTagsMagic { actual: [0; 8] },
        OpusPacketError::TruncatedVendorString {
            declared_len: 10,
            remaining: 2,
        },
        OpusPacketError::InvalidVendorUtf8,
        OpusPacketError::TruncatedCommentCount { remaining: 2 },
        OpusPacketError::ExcessiveCommentCount {
            count: 100_000,
            max_allowed: 65_536,
        },
        OpusPacketError::TruncatedCommentLength {
            index: 0,
            remaining: 1,
        },
        OpusPacketError::TruncatedCommentPayload {
            index: 0,
            declared_len: 8,
            remaining: 3,
        },
        OpusPacketError::InvalidCommentUtf8 { index: 0 },
        OpusPacketError::MissingCommentSeparator { index: 0 },
        OpusPacketError::InvalidCommentFieldName {
            index: 0,
            name: String::new(),
        },
        OpusPacketError::UnexpectedTrailingBytes { trailing_len: 4 },
        OpusPacketError::LengthOverflowU32 {
            field: "厂商字符串",
            len: usize::MAX,
        },
        OpusPacketError::InvalidR128GainValue {
            key: "R128_TRACK_GAIN".to_string(),
            value: "+100".to_string(),
        },
        OpusPacketError::DuplicateR128GainTag {
            key: "R128_ALBUM_GAIN".to_string(),
            count: 2,
        },
        OpusPacketError::InvalidSampleRateForPreSkip { sample_rate_hz: 0 },
    ];
    for err in sample_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}

#[test]
fn opus_tags_roundtrip_and_case_insensitive_lookup() -> Result<(), String> {
    let mut tags = OpusTags::new("unbound-daw-opus 1.0");
    tags.push_tag("TITLE", "夜曲第一号")
        .map_err(|err| err.to_string())?;
    tags.push_tag("artist", "肖邦")
        .map_err(|err| err.to_string())?;
    tags.push_tag("ARTIST", "无界交响乐团")
        .map_err(|err| err.to_string())?;
    tags.push_tag("COMMENT", "a=b=c 保留等号")
        .map_err(|err| err.to_string())?;
    let track_q = tags
        .set_r128_track_gain_db(-1.5)
        .map_err(|err| err.to_string())?;
    assert_eq!(track_q, -384);
    let album_q = tags
        .set_r128_album_gain_db(2.25)
        .map_err(|err| err.to_string())?;
    assert_eq!(album_q, 576);

    let encoded = tags.encode().map_err(|err| err.to_string())?;
    assert_eq!(&encoded[0..8], b"OpusTags");
    let decoded = OpusTags::decode_strict(&encoded).map_err(|err| err.to_string())?;
    assert_eq!(decoded, tags);

    assert_eq!(
        decoded.values_for_key("artist"),
        vec!["肖邦", "无界交响乐团"]
    );
    assert_eq!(decoded.values_for_key("comment"), vec!["a=b=c 保留等号"]);
    let grouped = decoded.grouped_entries();
    assert_eq!(
        grouped.get("ARTIST"),
        Some(&vec!["肖邦".to_string(), "无界交响乐团".to_string()])
    );

    let r128 = decoded
        .validate_r128_gains()
        .map_err(|err| err.to_string())?;
    assert_eq!(r128.track_gain_q7_8, Some(-384));
    assert_eq!(r128.album_gain_q7_8, Some(576));
    assert_eq!(r128.track_gain_db(), Some(-1.5));
    assert_eq!(r128.album_gain_db(), Some(2.25));

    let mut padded = tags.clone();
    padded.trailing_padding = vec![0, 0, 0, 0];
    let padded_bytes = padded.encode().map_err(|err| err.to_string())?;
    let decoded_padded = OpusTags::decode(&padded_bytes).map_err(|err| err.to_string())?;
    assert_eq!(decoded_padded.trailing_padding, vec![0, 0, 0, 0]);
    assert_eq!(
        OpusTags::decode_strict(&padded_bytes),
        Err(OpusPacketError::UnexpectedTrailingBytes { trailing_len: 4 })
    );
    Ok(())
}

#[test]
fn opus_r128_validation_and_effective_playback_gain() -> Result<(), String> {
    assert_eq!(
        parse_r128_gain_q7_8("R128_TRACK_GAIN", "-32768"),
        Ok(i16::MIN)
    );
    assert_eq!(
        parse_r128_gain_q7_8("R128_TRACK_GAIN", "32767"),
        Ok(i16::MAX)
    );
    assert_eq!(parse_r128_gain_q7_8("R128_TRACK_GAIN", "0"), Ok(0));

    for bad in [
        "", "-", "+128", " 128", "128 ", "32768", "-32769", "12.5", "abc",
    ] {
        assert!(matches!(
            parse_r128_gain_q7_8("R128_TRACK_GAIN", bad),
            Err(OpusPacketError::InvalidR128GainValue { .. })
        ));
    }

    let mut dup_tags = OpusTags::new("unbound-daw");
    dup_tags
        .push_tag("R128_TRACK_GAIN", "-256")
        .map_err(|err| err.to_string())?;
    dup_tags
        .push_tag("r128_track_gain", "-512")
        .map_err(|err| err.to_string())?;
    assert_eq!(
        dup_tags.validate_r128_gains(),
        Err(OpusPacketError::DuplicateR128GainTag {
            key: "R128_TRACK_GAIN".to_string(),
            count: 2,
        })
    );

    let mut dup_album = OpusTags::new("unbound-daw");
    dup_album
        .push_tag("R128_ALBUM_GAIN", "100")
        .map_err(|err| err.to_string())?;
    dup_album
        .push_tag("R128_ALBUM_GAIN", "200")
        .map_err(|err| err.to_string())?;
    assert_eq!(
        dup_album.validate_r128_gains(),
        Err(OpusPacketError::DuplicateR128GainTag {
            key: "R128_ALBUM_GAIN".to_string(),
            count: 2,
        })
    );

    let head = OpusHead::new_rtp(2, 3840, 48_000, -512).map_err(|err| err.to_string())?;
    let mut tags = OpusTags::new("unbound-daw");
    tags.set_r128_track_gain(256);
    tags.set_r128_album_gain(-768);

    let header_only = compute_effective_playback_gain(&head, &tags, PlaybackGainMode::HeaderOnly)
        .map_err(|err| err.to_string())?;
    assert_eq!(header_only.total_gain_q7_8, -512);
    assert_approx(header_only.total_gain_db, -2.0, 1e-9);
    assert_approx(header_only.linear_scale, 10.0_f64.powf(-2.0 / 20.0), 1e-9);

    let track_mode = compute_effective_playback_gain(&head, &tags, PlaybackGainMode::TrackGain)
        .map_err(|err| err.to_string())?;
    assert_eq!(track_mode.total_gain_q7_8, -256);
    assert_approx(track_mode.total_gain_db, -1.0, 1e-9);
    assert_approx(track_mode.linear_scale, 10.0_f64.powf(-1.0 / 20.0), 1e-9);

    let album_mode = compute_effective_playback_gain(&head, &tags, PlaybackGainMode::AlbumGain)
        .map_err(|err| err.to_string())?;
    assert_eq!(album_mode.total_gain_q7_8, -1280);
    assert_approx(album_mode.total_gain_db, -5.0, 1e-9);
    assert_approx(album_mode.linear_scale, 10.0_f64.powf(-5.0 / 20.0), 1e-9);
    Ok(())
}

#[test]
fn opus_tags_malformed_binary_inputs_are_rejected() {
    assert_eq!(
        OpusTags::decode(&[0u8; 8]),
        Err(OpusPacketError::OpusTagsTooShort {
            actual: 8,
            min_required: 16,
        })
    );

    let bad_magic = b"NotOpus!\x00\x00\x00\x00\x00\x00\x00\x00";
    assert!(matches!(
        OpusTags::decode(bad_magic),
        Err(OpusPacketError::InvalidOpusTagsMagic { .. })
    ));

    let mut trunc_vendor = Vec::new();
    trunc_vendor.extend_from_slice(b"OpusTags");
    trunc_vendor.extend_from_slice(&20u32.to_le_bytes());
    trunc_vendor.extend_from_slice(b"abcde");
    assert_eq!(
        OpusTags::decode(&trunc_vendor),
        Err(OpusPacketError::TruncatedVendorString {
            declared_len: 20,
            remaining: 5,
        })
    );

    let mut bad_vendor_utf8 = Vec::new();
    bad_vendor_utf8.extend_from_slice(b"OpusTags");
    bad_vendor_utf8.extend_from_slice(&2u32.to_le_bytes());
    bad_vendor_utf8.extend_from_slice(&[0xFF, 0xFE]);
    bad_vendor_utf8.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(
        OpusTags::decode(&bad_vendor_utf8),
        Err(OpusPacketError::InvalidVendorUtf8)
    );

    let mut trunc_count = Vec::new();
    trunc_count.extend_from_slice(b"OpusTags");
    trunc_count.extend_from_slice(&6u32.to_le_bytes());
    trunc_count.extend_from_slice(b"vendor");
    trunc_count.extend_from_slice(&[0u8; 2]);
    assert_eq!(
        OpusTags::decode(&trunc_count),
        Err(OpusPacketError::TruncatedCommentCount { remaining: 2 })
    );

    let mut huge_count = Vec::new();
    huge_count.extend_from_slice(b"OpusTags");
    huge_count.extend_from_slice(&0u32.to_le_bytes());
    huge_count.extend_from_slice(&100_000u32.to_le_bytes());
    assert_eq!(
        OpusTags::decode(&huge_count),
        Err(OpusPacketError::ExcessiveCommentCount {
            count: 100_000,
            max_allowed: 65_536,
        })
    );

    let mut missing_sep = Vec::new();
    missing_sep.extend_from_slice(b"OpusTags");
    missing_sep.extend_from_slice(&0u32.to_le_bytes());
    missing_sep.extend_from_slice(&1u32.to_le_bytes());
    missing_sep.extend_from_slice(&5u32.to_le_bytes());
    missing_sep.extend_from_slice(b"NOSEP");
    assert_eq!(
        OpusTags::decode(&missing_sep),
        Err(OpusPacketError::MissingCommentSeparator { index: 0 })
    );

    let mut bad_field_name = Vec::new();
    bad_field_name.extend_from_slice(b"OpusTags");
    bad_field_name.extend_from_slice(&0u32.to_le_bytes());
    bad_field_name.extend_from_slice(&1u32.to_le_bytes());
    bad_field_name.extend_from_slice(&5u32.to_le_bytes());
    bad_field_name.extend_from_slice(b"\x1F=val");
    assert_eq!(
        OpusTags::decode(&bad_field_name),
        Err(OpusPacketError::InvalidCommentFieldName {
            index: 0,
            name: "\x1F".to_string(),
        })
    );

    assert!(!is_valid_comment_field_name(""));
    assert!(!is_valid_comment_field_name("A=B"));
    assert!(!is_valid_comment_field_name("BAD\x7E"));
    assert!(is_valid_comment_field_name("R128_TRACK_GAIN"));
}
