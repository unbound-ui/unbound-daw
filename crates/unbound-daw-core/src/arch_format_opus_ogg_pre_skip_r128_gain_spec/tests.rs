use super::{
    ChannelMappingTable, GainApplicationMode, OpusHead, OpusHeaderSpecError, OpusTags,
    PreSkipTrimmer, audit_opus_headers, compute_end_trim_frames, parse_ogg_page_header,
    parse_opus_head, parse_opus_tags, q78_to_db, q78_to_linear_gain, resolve_effective_gain_q78,
    trim_packet_with_end_cap,
};
use std::collections::{BTreeMap, BTreeSet};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn build_test_head_bytes(family: u8, channels: u8, pre_skip: u16, gain_q78: i16) -> Vec<u8> {
    let head = OpusHead {
        version: 1,
        channels,
        pre_skip_48k: pre_skip,
        input_sample_rate_hz: 44_100,
        output_gain_q78: gain_q78,
        channel_mapping_family: family,
        channel_mapping: if family == 0 {
            None
        } else {
            Some(ChannelMappingTable {
                stream_count: channels,
                coupled_count: 0,
                mapping: (0..channels).collect(),
            })
        },
    };
    match head.encode() {
        Ok(v) => v,
        Err(_) => Vec::new(),
    }
}

#[test]
fn opus_head_family0_roundtrip_and_scaling() {
    let raw = build_test_head_bytes(0, 2, 312, -256);
    let parsed = parse_opus_head(&raw);
    assert!(parsed.is_ok());
    let Ok(head) = parsed else {
        return;
    };
    assert_eq!(head.version, 1);
    assert_eq!(head.channels, 2);
    assert_eq!(head.pre_skip_48k, 312);
    assert_eq!(head.input_sample_rate_hz, 44_100);
    assert_eq!(head.output_gain_q78, -256);
    assert!(approx_eq(head.output_gain_db(), -1.0, 1e-9));
    assert!(approx_eq(head.output_gain_linear(), 0.891_250_938_1, 1e-6));
    assert_eq!(head.pre_skip_at_rate(48_000), Ok(312));
    assert_eq!(head.pre_skip_at_rate(44_100), Ok(287));
    assert_eq!(
        head.pre_skip_at_rate(0),
        Err(OpusHeaderSpecError::InvalidSampleRate)
    );
}

#[test]
fn opus_head_family1_and_validation_errors() {
    let raw = build_test_head_bytes(1, 6, 384, 512);
    let parsed = parse_opus_head(&raw);
    assert!(parsed.is_ok());
    let Ok(head) = parsed else {
        return;
    };
    assert_eq!(head.channel_mapping_family, 1);
    assert!(head.channel_mapping.is_some());

    let short = vec![0u8; 10];
    assert!(matches!(
        parse_opus_head(&short),
        Err(OpusHeaderSpecError::BufferTooShort { .. })
    ));

    let mut bad_magic = raw.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        parse_opus_head(&bad_magic),
        Err(OpusHeaderSpecError::InvalidMagicSignature { .. })
    ));

    let mut bad_ver = raw.clone();
    bad_ver[8] = 16;
    assert_eq!(
        parse_opus_head(&bad_ver),
        Err(OpusHeaderSpecError::UnsupportedVersion { version: 16 })
    );

    let mut bad_ch = raw;
    bad_ch[9] = 0;
    assert_eq!(
        parse_opus_head(&bad_ch),
        Err(OpusHeaderSpecError::InvalidChannelCount)
    );
}

#[test]
fn opus_head_rejects_invalid_channel_mapping_index() {
    let mut bad = build_test_head_bytes(1, 3, 120, 0);
    bad[21] = 9;
    assert!(matches!(
        parse_opus_head(&bad),
        Err(OpusHeaderSpecError::InvalidChannelMapping { .. })
    ));
}

#[test]
fn opus_tags_r128_roundtrip_and_strict_parsing() {
    let mut comments = BTreeMap::new();
    comments.insert(String::from("R128_TRACK_GAIN"), vec![String::from("-512")]);
    comments.insert(String::from("R128_ALBUM_GAIN"), vec![String::from("+256")]);
    comments.insert(String::from("TITLE"), vec![String::from("测试音轨")]);

    let tags = OpusTags {
        vendor: String::from("unbound-daw"),
        comments,
        r128: super::R128GainMetadata {
            track_gain_q78: Some(-512),
            album_gain_q78: Some(256),
            recognized_keys: BTreeSet::from([
                String::from("R128_TRACK_GAIN"),
                String::from("R128_ALBUM_GAIN"),
            ]),
        },
    };
    let encoded = tags.encode();
    assert!(encoded.is_ok());
    let Ok(buf) = encoded else {
        return;
    };
    let decoded = parse_opus_tags(&buf);
    assert!(decoded.is_ok());
    let Ok(parsed) = decoded else {
        return;
    };
    assert_eq!(parsed.vendor, "unbound-daw");
    assert_eq!(parsed.r128.track_gain_q78, Some(-512));
    assert_eq!(parsed.r128.album_gain_q78, Some(256));
    assert_eq!(
        parsed.comments.get("TITLE").map(Vec::as_slice),
        Some(&[String::from("测试音轨")][..])
    );
}

#[test]
fn opus_tags_rejects_invalid_r128_value_and_malformed_entry() {
    let mut bad_comments = BTreeMap::new();
    bad_comments.insert(
        String::from("R128_TRACK_GAIN"),
        vec![String::from("-3.5dB")],
    );
    let bad_tags = OpusTags {
        vendor: String::from("v"),
        comments: bad_comments,
        r128: super::R128GainMetadata::default(),
    };
    let Ok(buf) = bad_tags.encode() else {
        return;
    };
    assert!(matches!(
        parse_opus_tags(&buf),
        Err(OpusHeaderSpecError::InvalidR128TagValue { .. })
    ));

    let mut raw = Vec::new();
    raw.extend_from_slice(b"OpusTags");
    raw.extend_from_slice(&1u32.to_le_bytes());
    raw.push(b'x');
    raw.extend_from_slice(&1u32.to_le_bytes());
    raw.extend_from_slice(&5u32.to_le_bytes());
    raw.extend_from_slice(b"NOSEP");
    assert!(matches!(
        parse_opus_tags(&raw),
        Err(OpusHeaderSpecError::MalformedTagsPacket { .. })
    ));
}

#[test]
fn effective_gain_modes_and_linear_conversion() {
    let head = OpusHead {
        version: 1,
        channels: 2,
        pre_skip_48k: 312,
        input_sample_rate_hz: 48_000,
        output_gain_q78: 256,
        channel_mapping_family: 0,
        channel_mapping: None,
    };
    let tags = OpusTags {
        vendor: String::from("test"),
        comments: BTreeMap::new(),
        r128: super::R128GainMetadata {
            track_gain_q78: Some(-768),
            album_gain_q78: Some(-512),
            recognized_keys: BTreeSet::new(),
        },
    };
    assert_eq!(
        resolve_effective_gain_q78(&head, &tags, GainApplicationMode::BypassAll),
        0
    );
    assert_eq!(
        resolve_effective_gain_q78(&head, &tags, GainApplicationMode::HeaderOnly),
        256
    );
    assert_eq!(
        resolve_effective_gain_q78(&head, &tags, GainApplicationMode::TrackWithHeader),
        -512
    );
    assert_eq!(
        resolve_effective_gain_q78(&head, &tags, GainApplicationMode::AlbumWithHeader),
        -256
    );
    assert!(approx_eq(q78_to_db(-512), -2.0, 1e-9));
    assert!(approx_eq(q78_to_linear_gain(0), 1.0, 1e-9));
}

#[test]
fn pre_skip_trimmer_across_multiple_packets_and_end_cap() {
    let trimmer_res = PreSkipTrimmer::new(3, 2);
    assert!(trimmer_res.is_ok());
    let Ok(mut trimmer) = trimmer_res else {
        return;
    };

    let p1 = vec![1.0_f32, -1.0, 2.0, -2.0];
    let o1 = trimmer.push_interleaved_f32(&p1, 0.5);
    assert!(o1.is_ok());
    let Ok(out1) = o1 else {
        return;
    };
    assert_eq!(out1.dropped_frames, 2);
    assert_eq!(out1.kept_frames, 0);
    assert!(out1.samples.is_empty());
    assert_eq!(trimmer.remaining_pre_skip(), 1);

    let p2 = vec![3.0_f32, -3.0, 4.0, -4.0, 5.0, -5.0];
    let o2 = trimmer.push_interleaved_f32(&p2, 0.5);
    assert!(o2.is_ok());
    let Ok(out2) = o2 else {
        return;
    };
    assert_eq!(out2.dropped_frames, 1);
    assert_eq!(out2.kept_frames, 2);
    assert_eq!(out2.samples, vec![2.0, -2.0, 2.5, -2.5]);
    assert_eq!(trimmer.trimmed_leading_frames(), 3);
    assert_eq!(trimmer.emitted_frames(), 2);

    assert_eq!(
        trimmer.push_interleaved_f32(&[1.0_f32], 1.0),
        Err(OpusHeaderSpecError::InvalidFrameCount)
    );

    let capped = trim_packet_with_end_cap(
        &[1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0],
        2,
        1,
        Some(2),
        1.0,
    );
    assert!(capped.is_ok());
    let Ok(cap_out) = capped else {
        return;
    };
    assert_eq!(cap_out.dropped_frames, 2);
    assert_eq!(cap_out.kept_frames, 2);
    assert_eq!(cap_out.samples, vec![2.0, 2.0, 3.0, 3.0]);
}

#[test]
fn ogg_page_header_and_end_trim_calculation() {
    let mut page = Vec::new();
    page.extend_from_slice(b"OggS");
    page.push(0);
    page.push(0x04);
    page.extend_from_slice(&48_000_u64.to_le_bytes());
    page.extend_from_slice(&42_u32.to_le_bytes());
    page.extend_from_slice(&7_u32.to_le_bytes());
    page.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
    page.push(2);
    page.push(4);
    page.push(2);
    page.extend_from_slice(&[1, 2, 3, 4, 5, 6]);

    let parsed = parse_ogg_page_header(&page);
    assert!(parsed.is_ok());
    let Ok(hdr) = parsed else {
        return;
    };
    assert!(!hdr.beginning_of_stream);
    assert!(hdr.end_of_stream);
    assert_eq!(hdr.granule_position_48k, 48_000);
    assert_eq!(hdr.serial_number, 42);
    assert_eq!(hdr.page_sequence, 7);
    assert_eq!(hdr.header_size, 29);
    assert_eq!(hdr.body_size, 6);

    assert_eq!(compute_end_trim_frames(48_000, 49_000, 312), 688);
    assert_eq!(compute_end_trim_frames(48_000, 48_000, 312), 0);

    let mut bad_page = page;
    bad_page[0] = b'Z';
    assert_eq!(
        parse_ogg_page_header(&bad_page),
        Err(OpusHeaderSpecError::OggPageSyncNotFound)
    );
}

#[test]
fn audit_fingerprint_is_deterministic_and_sensitive_to_mode() {
    let head = OpusHead {
        version: 1,
        channels: 2,
        pre_skip_48k: 312,
        input_sample_rate_hz: 48_000,
        output_gain_q78: 0,
        channel_mapping_family: 0,
        channel_mapping: None,
    };
    let tags = OpusTags {
        vendor: String::from("unbound"),
        comments: BTreeMap::new(),
        r128: super::R128GainMetadata {
            track_gain_q78: Some(-256),
            album_gain_q78: Some(-128),
            recognized_keys: BTreeSet::from([
                String::from("R128_TRACK_GAIN"),
                String::from("R128_ALBUM_GAIN"),
            ]),
        },
    };
    let a1 = audit_opus_headers(&head, &tags, 48_000, GainApplicationMode::TrackWithHeader);
    let a2 = audit_opus_headers(&head, &tags, 48_000, GainApplicationMode::TrackWithHeader);
    let a3 = audit_opus_headers(&head, &tags, 48_000, GainApplicationMode::AlbumWithHeader);
    assert_eq!(a1, a2);
    assert_ne!(
        a1.as_ref().map(|x| x.fingerprint_u64),
        a3.as_ref().map(|x| x.fingerprint_u64)
    );
    assert_eq!(a1.as_ref().map(|x| x.effective_gain_q78), Ok(-256));
    assert_eq!(a3.as_ref().map(|x| x.effective_gain_q78), Ok(-128));
}
