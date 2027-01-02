use super::{
    OggPageHeader, OggPageTracker, OggSerialPolicy, OggVorbisSpecError, VorbisSpecLimits,
    compute_ogg_crc32, parse_ogg_page_header, parse_vorbis_comment_header, parse_vorbis_id_header,
    validate_ogg_page_frame, validate_ogg_vorbis_pair, validate_serial_number,
    validate_vorbis_comment_field_name,
};

fn build_ogg_page(
    header_type: u8,
    granule: u64,
    serial: u32,
    sequence: u32,
    body: &[u8],
) -> Vec<u8> {
    let mut segs = Vec::new();
    let mut remaining = body.len();
    while remaining >= 255 {
        segs.push(255u8);
        remaining -= 255;
    }
    segs.push(remaining as u8);

    let mut page = Vec::with_capacity(27 + segs.len() + body.len());
    page.extend_from_slice(&[0x4F, 0x67, 0x67, 0x53]);
    page.push(0);
    page.push(header_type);
    page.extend_from_slice(&granule.to_le_bytes());
    page.extend_from_slice(&serial.to_le_bytes());
    page.extend_from_slice(&sequence.to_le_bytes());
    page.extend_from_slice(&0u32.to_le_bytes());
    page.push(segs.len() as u8);
    page.extend_from_slice(&segs);
    page.extend_from_slice(body);

    let crc = compute_ogg_crc32(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

fn build_vorbis_id(
    channels: u8,
    sample_rate: u32,
    min_br: i32,
    nom_br: i32,
    max_br: i32,
    bs_byte: u8,
    framing: u8,
) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(30);
    pkt.push(0x01);
    pkt.extend_from_slice(b"vorbis");
    pkt.extend_from_slice(&0u32.to_le_bytes());
    pkt.push(channels);
    pkt.extend_from_slice(&sample_rate.to_le_bytes());
    pkt.extend_from_slice(&max_br.to_le_bytes());
    pkt.extend_from_slice(&nom_br.to_le_bytes());
    pkt.extend_from_slice(&min_br.to_le_bytes());
    pkt.push(bs_byte);
    pkt.push(framing);
    pkt
}

fn build_vorbis_comment(vendor: &str, comments: &[&[u8]], framing: u8) -> Vec<u8> {
    let mut pkt = Vec::new();
    pkt.push(0x03);
    pkt.extend_from_slice(b"vorbis");
    pkt.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    pkt.extend_from_slice(vendor.as_bytes());
    pkt.extend_from_slice(&(comments.len() as u32).to_le_bytes());
    for item in comments {
        pkt.extend_from_slice(&(item.len() as u32).to_le_bytes());
        pkt.extend_from_slice(item);
    }
    pkt.push(framing);
    pkt
}

#[test]
fn ogg_page_frame_valid_and_crc_checked() {
    let id = build_vorbis_id(2, 48_000, 96_000, 128_000, 192_000, 0xB8, 0x01);
    let page = build_ogg_page(0x02, 0, 0x1234_5678, 0, &id);
    let header = match validate_ogg_page_frame(&page, OggSerialPolicy::default()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(header.is_bos());
    assert!(!header.is_eos());
    assert!(!header.is_continuation());
    assert_eq!(header.bitstream_serial_number, 0x1234_5678);
    assert_eq!(header.page_sequence_number, 0);
    assert_eq!(header.packet_spans(), (vec![30], None));

    let mut bad = page;
    bad[28] ^= 0xFF;
    let err = validate_ogg_page_frame(&bad, OggSerialPolicy::default());
    assert!(matches!(
        err,
        Err(OggVorbisSpecError::OggCrcMismatch { .. })
    ));
}

#[test]
fn ogg_page_header_rejects_bad_capture_version_and_flags() {
    let short_err = parse_ogg_page_header(&[0x4F, 0x67, 0x67]);
    assert!(matches!(
        short_err,
        Err(OggVorbisSpecError::OggHeaderTooShort { .. })
    ));

    let mut page = build_ogg_page(0x02, 0, 10, 0, &[1, 2, 3]);
    page[0] = 0x00;
    assert!(matches!(
        parse_ogg_page_header(&page),
        Err(OggVorbisSpecError::InvalidOggCapture { .. })
    ));

    let mut page_ver = build_ogg_page(0x02, 0, 10, 0, &[1, 2, 3]);
    page_ver[4] = 1;
    assert!(matches!(
        parse_ogg_page_header(&page_ver),
        Err(OggVorbisSpecError::UnsupportedOggVersion { version: 1 })
    ));

    let mut page_flag = build_ogg_page(0x02, 0, 10, 0, &[1, 2, 3]);
    page_flag[5] = 0x08;
    assert!(matches!(
        parse_ogg_page_header(&page_flag),
        Err(OggVorbisSpecError::InvalidOggHeaderFlags { flags: 0x08 })
    ));
}

#[test]
fn serial_number_policy_and_tracker_boundaries() {
    let policy = OggSerialPolicy::default();
    assert!(matches!(
        validate_serial_number(0, policy),
        Err(OggVorbisSpecError::InvalidSerialNumber { serial: 0, .. })
    ));
    assert!(matches!(
        validate_serial_number(u32::MAX, policy),
        Err(OggVorbisSpecError::InvalidSerialNumber {
            serial: u32::MAX,
            ..
        })
    ));

    let mut tracker = OggPageTracker::new(policy);
    let bos = OggPageHeader {
        version: 0,
        header_type: 0x02,
        granule_position: 0,
        bitstream_serial_number: 42,
        page_sequence_number: 0,
        crc_checksum: 0,
        segment_table: vec![4],
        body_len: 4,
    };
    assert!(tracker.observe(&bos).is_ok());
    assert!(tracker.active_serials().contains(&42));
    assert!(matches!(
        tracker.observe(&bos),
        Err(OggVorbisSpecError::DuplicateBosSerial { serial: 42 })
    ));

    let gap = OggPageHeader {
        header_type: 0x00,
        page_sequence_number: 2,
        ..bos.clone()
    };
    assert!(matches!(
        tracker.observe(&gap),
        Err(OggVorbisSpecError::SequenceGap {
            serial: 42,
            expected: 1,
            actual: 2
        })
    ));

    let next = OggPageHeader {
        header_type: 0x04,
        page_sequence_number: 1,
        ..bos
    };
    assert!(tracker.observe(&next).is_ok());
    assert!(tracker.completed_serials().contains(&42));
    assert!(tracker.active_serials().is_empty());

    let after_eos = OggPageHeader {
        header_type: 0x00,
        page_sequence_number: 2,
        ..next
    };
    assert!(matches!(
        tracker.observe(&after_eos),
        Err(OggVorbisSpecError::PacketAfterEos { serial: 42 })
    ));
}

#[test]
fn tracker_rejects_missing_bos_and_non_zero_initial_seq() {
    let mut tracker = OggPageTracker::new(OggSerialPolicy::default());
    let no_bos = OggPageHeader {
        version: 0,
        header_type: 0x00,
        granule_position: u64::MAX,
        bitstream_serial_number: 7,
        page_sequence_number: 0,
        crc_checksum: 0,
        segment_table: vec![255, 10],
        body_len: 265,
    };
    assert!(no_bos.is_granule_unset());
    assert!(matches!(
        tracker.observe(&no_bos),
        Err(OggVorbisSpecError::MissingBosForSerial { serial: 7 })
    ));

    let bad_seq = OggPageHeader {
        header_type: 0x02,
        page_sequence_number: 3,
        ..no_bos
    };
    assert!(matches!(
        tracker.observe(&bad_seq),
        Err(OggVorbisSpecError::NonZeroInitialSequence {
            serial: 7,
            sequence: 3
        })
    ));
}

#[test]
fn vorbis_id_header_valid_and_boundary_errors() {
    let limits = VorbisSpecLimits::default();
    let valid = build_vorbis_id(2, 44_100, 64_000, 128_000, 256_000, 0xB8, 0x01);
    let parsed = match parse_vorbis_id_header(&valid, limits) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(parsed.audio_channels, 2);
    assert_eq!(parsed.audio_sample_rate, 44_100);
    assert_eq!(parsed.blocksize_0, 256);
    assert_eq!(parsed.blocksize_1, 2_048);

    let bad_ch = build_vorbis_id(0, 44_100, 0, 128_000, 0, 0xB8, 0x01);
    assert!(matches!(
        parse_vorbis_id_header(&bad_ch, limits),
        Err(OggVorbisSpecError::InvalidAudioChannels { channels: 0, .. })
    ));

    let bad_rate = build_vorbis_id(2, 4_000, 0, 128_000, 0, 0xB8, 0x01);
    assert!(matches!(
        parse_vorbis_id_header(&bad_rate, limits),
        Err(OggVorbisSpecError::InvalidSampleRate {
            sample_rate: 4_000,
            ..
        })
    ));

    let bad_br = build_vorbis_id(2, 44_100, 200_000, 128_000, 100_000, 0xB8, 0x01);
    assert!(matches!(
        parse_vorbis_id_header(&bad_br, limits),
        Err(OggVorbisSpecError::InvalidBitrateBounds { .. })
    ));

    let bad_bs = build_vorbis_id(2, 44_100, 0, 128_000, 0, 0x8B, 0x01);
    assert!(matches!(
        parse_vorbis_id_header(&bad_bs, limits),
        Err(OggVorbisSpecError::InvalidBlocksize {
            blocksize_0: 2_048,
            blocksize_1: 256
        })
    ));

    let bad_framing = build_vorbis_id(2, 44_100, 0, 128_000, 0, 0xB8, 0x03);
    assert!(matches!(
        parse_vorbis_id_header(&bad_framing, limits),
        Err(OggVorbisSpecError::InvalidFramingFlag { flag: 0x03, .. })
    ));

    let mut trailing = valid;
    trailing.push(0x00);
    assert!(matches!(
        parse_vorbis_id_header(&trailing, limits),
        Err(OggVorbisSpecError::TrailingBytesAfterFraming { extra: 1, .. })
    ));
}

#[test]
fn vorbis_comment_header_utf8_and_field_validation() {
    let limits = VorbisSpecLimits::default();
    assert!(validate_vorbis_comment_field_name("TITLE"));
    assert!(validate_vorbis_comment_field_name("replaygain_track_gain"));
    assert!(!validate_vorbis_comment_field_name(""));
    assert!(!validate_vorbis_comment_field_name("A=B"));
    assert!(!validate_vorbis_comment_field_name("标题"));

    let tags: [&[u8]; 3] = [
        "TITLE=测试曲目".as_bytes(),
        "artist=Unbound DAW".as_bytes(),
        "ARTIST=第二位作者".as_bytes(),
    ];
    let pkt = build_vorbis_comment("unbound-daw-encoder", &tags, 0x01);
    let parsed = match parse_vorbis_comment_header(&pkt, limits) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(parsed.vendor, "unbound-daw-encoder");
    assert_eq!(parsed.comments.len(), 3);
    let grouped = parsed.grouped_uppercase();
    assert_eq!(
        grouped.get("ARTIST").cloned(),
        Some(vec!["Unbound DAW".to_string(), "第二位作者".to_string()])
    );

    let bad_utf8: [&[u8]; 1] = [b"TITLE=\xFF\xFE"];
    let bad_pkt = build_vorbis_comment("enc", &bad_utf8, 0x01);
    assert!(matches!(
        parse_vorbis_comment_header(&bad_pkt, limits),
        Err(OggVorbisSpecError::InvalidUtf8 { .. })
    ));

    let missing_eq: [&[u8]; 1] = [b"NO_SEPARATOR"];
    let eq_pkt = build_vorbis_comment("enc", &missing_eq, 0x01);
    assert!(matches!(
        parse_vorbis_comment_header(&eq_pkt, limits),
        Err(OggVorbisSpecError::MissingCommentSeparator { index: 0 })
    ));

    let ctrl_char: [&[u8]; 1] = [b"NOTE=abc\x07def"];
    let ctrl_pkt = build_vorbis_comment("enc", &ctrl_char, 0x01);
    assert!(matches!(
        parse_vorbis_comment_header(&ctrl_pkt, limits),
        Err(OggVorbisSpecError::InvalidCommentControlChar {
            index: 0,
            byte: 0x07
        })
    ));

    let mut overflow_pkt = build_vorbis_comment("enc", &[], 0x01);
    overflow_pkt[7..11].copy_from_slice(&999u32.to_le_bytes());
    assert!(matches!(
        parse_vorbis_comment_header(&overflow_pkt, limits),
        Err(OggVorbisSpecError::VendorLengthOverflow {
            vendor_len: 999,
            ..
        })
    ));
}

#[test]
fn validate_ogg_vorbis_pair_checks_serial_and_sequence() {
    let policy = OggSerialPolicy::default();
    let limits = VorbisSpecLimits::default();
    let id_pkt = build_vorbis_id(2, 48_000, 0, 128_000, 0, 0xB8, 0x01);
    let comment_pkt = build_vorbis_comment("unbound-daw", &["TITLE=夜曲".as_bytes()], 0x01);

    let id_page = parse_ogg_page_header(&build_ogg_page(0x02, 0, 1001, 0, &id_pkt));
    let comment_page = parse_ogg_page_header(&build_ogg_page(0x00, 0, 1001, 1, &comment_pkt));
    let (id_page, comment_page) = match (id_page, comment_page) {
        (Ok(a), Ok(b)) => (a, b),
        _ => {
            assert!(false, "测试页头解析失败");
            return;
        }
    };

    let report = match validate_ogg_vorbis_pair(
        &id_page,
        &comment_page,
        &id_pkt,
        &comment_pkt,
        policy,
        limits,
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.serial_number, 1001);
    assert_eq!(
        report.grouped_tags.get("TITLE").cloned(),
        Some(vec!["夜曲".to_string()])
    );

    let wrong_serial = OggPageHeader {
        bitstream_serial_number: 2002,
        ..comment_page.clone()
    };
    assert!(matches!(
        validate_ogg_vorbis_pair(
            &id_page,
            &wrong_serial,
            &id_pkt,
            &comment_pkt,
            policy,
            limits
        ),
        Err(OggVorbisSpecError::SerialMismatch {
            id_serial: 1001,
            comment_serial: 2002
        })
    ));

    let comment_bos = OggPageHeader {
        header_type: 0x02,
        ..comment_page
    };
    assert!(matches!(
        validate_ogg_vorbis_pair(
            &id_page,
            &comment_bos,
            &id_pkt,
            &comment_pkt,
            policy,
            limits
        ),
        Err(OggVorbisSpecError::CommentPageCannotBeBos { serial: 1001 })
    ));
}
