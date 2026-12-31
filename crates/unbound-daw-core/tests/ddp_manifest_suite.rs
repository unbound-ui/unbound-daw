#[allow(dead_code, unused_imports)]
#[path = "../src/ddp_package_manifest/mod.rs"]
mod ddp_package_manifest;

use std::collections::BTreeMap;

use ddp_package_manifest::{
    CD_SECTOR_AUDIO_BYTES, CD_TEXT_PACK_BYTES, CdTextEntry, DDP_VERSION_STRING, DDPID_RECORD_BYTES,
    DDPMS_RECORD_BYTES, DdpPackageDescriptor, DdpSpecError, DdpTrackPqEntry, MAX_CD_TRACKS,
    MIN_CD_TRACK_FRAMES, MIN_FIRST_TRACK_PREGAP_FRAMES, RedBookTime, crc16_ccitt, crc32_ieee,
    decode_ddp_spec_ext, decode_ddpid, encode_cd_text, encode_ddp_artifacts, encode_ddp_spec_ext,
    encode_ddpid, encode_ddpms, encode_ddppq, format_checksums_manifest, frames_to_red_book_time,
    md5_digest, md5_hex, model::validate_image_filename, red_book_time_to_frames,
    validate_descriptor, validate_isrc, validate_upc_ean, verify_cd_text_crc,
    verify_checksums_manifest, verify_ddp_artifacts, verify_ddpid_ddpms,
};

fn build_track(
    track_number: u8,
    isrc: Option<&str>,
    index0_frame: u64,
    pre_gap_frames: u32,
    playable_frames: u64,
    copy_permitted: bool,
    pre_emphasis: bool,
    title: &str,
) -> DdpTrackPqEntry {
    let index1_frame = index0_frame + u64::from(pre_gap_frames);
    let end_frame = index1_frame + playable_frames;
    DdpTrackPqEntry {
        track_number,
        isrc: isrc.map(str::to_string),
        pre_gap_frames,
        index0_frame,
        index1_frame,
        end_frame,
        copy_permitted,
        pre_emphasis,
        cd_text: CdTextEntry {
            title: title.to_string(),
            performer: "无界乐团".to_string(),
            songwriter: "林深".to_string(),
            composer: "陈屿".to_string(),
            message: "".to_string(),
        },
    }
}

fn base_descriptor() -> DdpPackageDescriptor {
    let t1 = build_track(1, Some("CNAB12600001"), 0, 150, 600, true, false, "序曲");
    let t2 = build_track(
        2,
        Some("CNAB12600002"),
        t1.end_frame,
        75,
        900,
        false,
        true,
        "远航",
    );
    let total_disc_frames = t2.end_frame;
    let mut file_crc32 = BTreeMap::new();
    file_crc32.insert("SD".to_string(), 0xABCD_1234);
    let mut file_md5_hex = BTreeMap::new();
    file_md5_hex.insert(
        "SD".to_string(),
        "900150983cd24fb0d6963f7d28e17f72".to_string(),
    );
    DdpPackageDescriptor {
        ddp_version: DDP_VERSION_STRING.to_string(),
        catalog_upc_ean: Some("036000291452".to_string()),
        album_cd_text: CdTextEntry {
            title: "晨曦之声".to_string(),
            performer: "无界乐团".to_string(),
            songwriter: "林深".to_string(),
            composer: "陈屿".to_string(),
            message: "母带验收测试版".to_string(),
        },
        total_disc_frames,
        image_filename: "SD".to_string(),
        tracks: vec![t1, t2],
        file_crc32,
        file_md5_hex,
    }
}

#[test]
fn upc_ean_strict_length_digit_and_check_boundaries() {
    assert_eq!(validate_upc_ean("000000000000"), Ok(()));
    assert_eq!(validate_upc_ean("0000000000000"), Ok(()));
    assert_eq!(validate_upc_ean("036000291452"), Ok(()));
    assert_eq!(validate_upc_ean("4006381333931"), Ok(()));
    for bad in [
        "",
        "03600029145",
        "03600029145200",
        "036000291453",
        "4006381333932",
        "036000-91452",
        "03600029145 ",
        "03600029145A",
        "０３６０００２９１４５２",
    ] {
        assert_eq!(
            validate_upc_ean(bad),
            Err(DdpSpecError::InvalidUpcEanCheckDigit(bad.to_string()))
        );
    }
}

#[test]
fn isrc_strict_iso_3901_boundaries() {
    assert_eq!(validate_isrc("CNAB12600001"), Ok(()));
    assert_eq!(validate_isrc("US0009999999"), Ok(()));
    assert_eq!(validate_isrc("GBZZZ0000000"), Ok(()));
    for bad in [
        "",
        "CNAB1260000",
        "CNAB126000012",
        "cnAB12600001",
        "C1AB12600001",
        "CNab12600001",
        "CNAB1A600001",
        "CNAB1260000A",
        "CN-AB1-26-00001",
    ] {
        assert_eq!(
            validate_isrc(bad),
            Err(DdpSpecError::InvalidIsrcFormat(bad.to_string()))
        );
    }
}

#[test]
fn red_book_time_edge_values_and_parse_rejections() {
    let cases = [
        (
            0u64,
            RedBookTime {
                minutes: 0,
                seconds: 0,
                frames: 0,
            },
            "00:00:00",
        ),
        (
            74,
            RedBookTime {
                minutes: 0,
                seconds: 0,
                frames: 74,
            },
            "00:00:74",
        ),
        (
            75,
            RedBookTime {
                minutes: 0,
                seconds: 1,
                frames: 0,
            },
            "00:01:00",
        ),
        (
            4499,
            RedBookTime {
                minutes: 0,
                seconds: 59,
                frames: 74,
            },
            "00:59:74",
        ),
        (
            4500,
            RedBookTime {
                minutes: 1,
                seconds: 0,
                frames: 0,
            },
            "01:00:00",
        ),
        (
            359_999,
            RedBookTime {
                minutes: 79,
                seconds: 59,
                frames: 74,
            },
            "79:59:74",
        ),
        (
            449_999,
            RedBookTime {
                minutes: 99,
                seconds: 59,
                frames: 74,
            },
            "99:59:74",
        ),
    ];
    for (frames, expected, formatted) in cases {
        assert_eq!(frames_to_red_book_time(frames), Ok(expected));
        assert_eq!(red_book_time_to_frames(expected), Ok(frames));
        assert_eq!(expected.format_mm_ss_ff(), formatted);
        assert_eq!(RedBookTime::parse_mm_ss_ff(formatted), Ok(expected));
    }
    assert_eq!(
        frames_to_red_book_time(450_000),
        Err(DdpSpecError::InvalidRedBookTime)
    );
    assert_eq!(
        red_book_time_to_frames(RedBookTime {
            minutes: 100,
            seconds: 0,
            frames: 0,
        }),
        Err(DdpSpecError::InvalidRedBookTime)
    );
    for bad in [
        "",
        "0:00:00",
        "00:0:00",
        "00:00:0",
        "00:00",
        "00:00:00:00",
        "00:60:00",
        "00:00:75",
        "aa:00:00",
    ] {
        assert_eq!(
            RedBookTime::parse_mm_ss_ff(bad),
            Err(DdpSpecError::InvalidRedBookTime)
        );
    }
}

#[test]
fn image_filename_rejects_traversal_control_unicode_and_overlong() {
    assert_eq!(validate_image_filename("SD"), Ok(()));
    assert_eq!(validate_image_filename("audio_master-01.bin"), Ok(()));
    let exact_64 = "A".repeat(64);
    assert_eq!(validate_image_filename(&exact_64), Ok(()));
    let over_65 = "A".repeat(65);
    for bad in [
        "",
        over_65.as_str(),
        "../SD",
        "dir/SD",
        "dir\\SD",
        "..",
        "a..b",
        "镜像.bin",
        "SD\n",
        "SD\0",
    ] {
        assert_eq!(
            validate_image_filename(bad),
            Err(DdpSpecError::InvalidImageFilename(bad.to_string()))
        );
    }
}

#[test]
fn descriptor_accepts_max_99_tracks_and_exact_disc_capacity() {
    let mut tracks = Vec::with_capacity(MAX_CD_TRACKS);
    let mut cursor = 0u64;
    for idx in 0..MAX_CD_TRACKS {
        let number = (idx + 1) as u8;
        let pregap = if idx == 0 {
            MIN_FIRST_TRACK_PREGAP_FRAMES
        } else {
            0
        };
        let isrc = format!("CNAB126{number:05}");
        let entry = build_track(
            number,
            Some(&isrc),
            cursor,
            pregap,
            MIN_CD_TRACK_FRAMES,
            false,
            false,
            "曲目",
        );
        cursor = entry.end_frame;
        tracks.push(entry);
    }
    let mut desc = DdpPackageDescriptor {
        ddp_version: DDP_VERSION_STRING.to_string(),
        catalog_upc_ean: None,
        album_cd_text: CdTextEntry::default(),
        total_disc_frames: cursor,
        image_filename: "SD".to_string(),
        tracks,
        file_crc32: BTreeMap::new(),
        file_md5_hex: BTreeMap::new(),
    };
    assert_eq!(validate_descriptor(&desc), Ok(()));

    desc.tracks.push(build_track(
        100,
        None,
        cursor,
        0,
        MIN_CD_TRACK_FRAMES,
        false,
        false,
        "超限",
    ));
    desc.total_disc_frames += MIN_CD_TRACK_FRAMES;
    assert_eq!(
        validate_descriptor(&desc),
        Err(DdpSpecError::TooManyTracks(100))
    );

    let mut exact_cap = base_descriptor();
    exact_cap.total_disc_frames = 359_999;
    assert_eq!(validate_descriptor(&exact_cap), Ok(()));
    exact_cap.total_disc_frames = 360_000;
    assert_eq!(
        validate_descriptor(&exact_cap),
        Err(DdpSpecError::DiscCapacityExceeded(360_000))
    );
}

#[test]
fn descriptor_validates_version_order_pregap_isrc_and_frame_ranges() {
    let mut bad_ver = base_descriptor();
    bad_ver.ddp_version = "2.01".to_string();
    assert_eq!(
        validate_descriptor(&bad_ver),
        Err(DdpSpecError::InvalidVersion("2.01".to_string()))
    );

    let mut bad_order = base_descriptor();
    bad_order.tracks[0].track_number = 0;
    assert_eq!(
        validate_descriptor(&bad_order),
        Err(DdpSpecError::InvalidTrackOrder(0))
    );

    let mut min_pregap = base_descriptor();
    min_pregap.tracks[0].pre_gap_frames = 149;
    min_pregap.tracks[0].index1_frame = 149;
    assert_eq!(
        validate_descriptor(&min_pregap),
        Err(DdpSpecError::InvalidFirstTrackPreGap(149))
    );

    let mut overlap = base_descriptor();
    overlap.tracks[1].index0_frame = overlap.tracks[0].end_frame - 1;
    overlap.tracks[1].index1_frame = overlap.tracks[1].index0_frame + 75;
    assert_eq!(
        validate_descriptor(&overlap),
        Err(DdpSpecError::InvalidFrameRange { track_number: 2 })
    );

    let mut pregap_mismatch = base_descriptor();
    pregap_mismatch.tracks[1].pre_gap_frames = 74;
    assert_eq!(
        validate_descriptor(&pregap_mismatch),
        Err(DdpSpecError::InvalidFrameRange { track_number: 2 })
    );

    let mut past_total = base_descriptor();
    past_total.total_disc_frames -= 1;
    assert_eq!(
        validate_descriptor(&past_total),
        Err(DdpSpecError::InvalidFrameRange { track_number: 2 })
    );

    let mut exact_min = base_descriptor();
    exact_min.tracks[1].end_frame = exact_min.tracks[1].index1_frame + MIN_CD_TRACK_FRAMES;
    assert_eq!(validate_descriptor(&exact_min), Ok(()));
    exact_min.tracks[1].end_frame = exact_min.tracks[1].index1_frame + MIN_CD_TRACK_FRAMES - 1;
    assert_eq!(
        validate_descriptor(&exact_min),
        Err(DdpSpecError::TrackTooShort {
            track_number: 2,
            frames: MIN_CD_TRACK_FRAMES - 1,
        })
    );

    let mut none_isrc = base_descriptor();
    none_isrc.tracks[0].isrc = None;
    none_isrc.tracks[1].isrc = None;
    assert_eq!(validate_descriptor(&none_isrc), Ok(()));
}

#[test]
fn md5_crc32_crc16_and_manifest_validation_boundaries() {
    assert_eq!(crc32_ieee(b""), 0x0000_0000);
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc16_ccitt(b""), 0xFFFF);
    assert_eq!(
        md5_digest(b""),
        [
            0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8,
            0x42, 0x7e
        ]
    );
    assert_eq!(
        md5_hex(
            b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
        ),
        "57edf4a22be3c955ac49da2e2107b67a"
    );
    for len in [55usize, 56, 63, 64, 65, 119, 120, 128] {
        let data = vec![0xA5u8; len];
        let hex = md5_hex(&data);
        assert_eq!(hex.len(), 32);
        let mut altered = data;
        altered[len - 1] ^= 0x01;
        assert_ne!(md5_hex(&altered), hex);
    }

    let empty_files: BTreeMap<String, &[u8]> = BTreeMap::new();
    let empty_manifest = format_checksums_manifest(&empty_files);
    assert_eq!(
        verify_checksums_manifest(&empty_manifest, &empty_files),
        Ok(())
    );

    let payload = b"123456789";
    let mut files: BTreeMap<String, &[u8]> = BTreeMap::new();
    files.insert("A".to_string(), &payload[..]);
    let upper = format!(
        "\nA CRC32=CBF43926 MD5={}\n\n",
        md5_hex(payload).to_ascii_uppercase()
    );
    assert_eq!(verify_checksums_manifest(&upper, &files), Ok(()));

    let md5 = md5_hex(payload);
    for malformed in [
        "A CRC32=CBF43926\n",
        "A CRC32=CBF43926 MD5=d41d8cd98f00b204e9800998ecf8427e EXTRA\n",
        "A BAD=CBF43926 MD5=d41d8cd98f00b204e9800998ecf8427e\n",
        "A CRC32=CBF43926 BAD=d41d8cd98f00b204e9800998ecf8427e\n",
        "A CRC32=ZZZZZZZZ MD5=d41d8cd98f00b204e9800998ecf8427e\n",
        "A CRC32=CBF43926 MD5=1234\n",
        &format!("A CRC32=CBF43926 MD5={md5}\nA CRC32=CBF43926 MD5={md5}\n"),
        &format!(
            "A CRC32=CBF43926 MD5={md5}\nB CRC32=00000000 MD5=d41d8cd98f00b204e9800998ecf8427e\n"
        ),
    ] {
        assert!(verify_checksums_manifest(malformed, &files).is_err());
    }
    assert_eq!(
        verify_checksums_manifest("", &files),
        Err(DdpSpecError::ChecksumMismatch {
            filename: "A".to_string(),
        })
    );
}

#[test]
fn ddpid_and_ddpms_encoding_and_rejection_boundaries() {
    let mut desc = base_descriptor();
    desc.catalog_upc_ean = None;
    let id = encode_ddpid(&desc);
    assert!(id.is_ok());
    if let Ok(mut raw) = id {
        assert_eq!(raw.len(), DDPID_RECORD_BYTES);
        let parsed = decode_ddpid(&raw);
        assert!(parsed.is_ok());
        if let Ok(header) = parsed {
            assert_eq!(header.upc_ean, "");
            assert_eq!(header.ddp_version, "2.00");
            assert_eq!(header.total_disc_frames, desc.total_disc_frames);
            assert_eq!(header.track_count, 2);
        }
        assert_eq!(
            decode_ddpid(&[]),
            Err(DdpSpecError::TruncatedRecord("DDPID"))
        );
        assert_eq!(
            decode_ddpid(&raw[..DDPID_RECORD_BYTES - 1]),
            Err(DdpSpecError::TruncatedRecord("DDPID"))
        );

        let mut extended = raw.to_vec();
        extended.extend_from_slice(b"TAIL");
        assert!(decode_ddpid(&extended).is_ok());

        let mut bad_prefix = raw;
        bad_prefix[0..8].copy_from_slice(b"DDP 1.00");
        assert_eq!(
            decode_ddpid(&bad_prefix),
            Err(DdpSpecError::InvalidVersion("DDP 1.00".to_string()))
        );

        let mut bad_ver = raw;
        bad_ver[52..56].copy_from_slice(b"1.99");
        assert_eq!(
            decode_ddpid(&bad_ver),
            Err(DdpSpecError::InvalidVersion("1.99".to_string()))
        );

        let mut bad_utf8 = raw;
        bad_utf8[0] = 0xFF;
        assert!(matches!(
            decode_ddpid(&bad_utf8),
            Err(DdpSpecError::DecodeFailed(_))
        ));

        let mut bad_frames = raw;
        bad_frames[35..43].copy_from_slice(b"0000ABCD");
        assert!(matches!(
            decode_ddpid(&bad_frames),
            Err(DdpSpecError::DecodeFailed(_))
        ));

        raw[43..45].copy_from_slice(b"XX");
        assert!(matches!(
            decode_ddpid(&raw),
            Err(DdpSpecError::DecodeFailed(_))
        ));
    }

    let ms = encode_ddpms(&desc, 222, 360);
    assert!(ms.is_ok());
    if let Ok(bytes) = ms {
        assert_eq!(bytes.len(), DDPMS_RECORD_BYTES * 3);
        let expected_audio_len = format!(
            "{:012}",
            desc.total_disc_frames * CD_SECTOR_AUDIO_BYTES as u64
        );
        assert_eq!(&bytes[6..18], expected_audio_len.as_bytes());
        assert_eq!(
            &bytes[DDPMS_RECORD_BYTES + 6..DDPMS_RECORD_BYTES + 18],
            b"000000000222"
        );
        assert_eq!(
            &bytes[DDPMS_RECORD_BYTES * 2 + 6..DDPMS_RECORD_BYTES * 2 + 18],
            b"000000000360"
        );
        if let Ok(id_bytes) = encode_ddpid(&desc) {
            assert_eq!(verify_ddpid_ddpms(&desc, &id_bytes, &bytes), Ok(()));
            assert_eq!(
                verify_ddpid_ddpms(&desc, &id_bytes[..127], &bytes),
                Err(DdpSpecError::TruncatedRecord("DDPID"))
            );
            assert_eq!(
                verify_ddpid_ddpms(&desc, &id_bytes, &[]),
                Err(DdpSpecError::TruncatedRecord("DDPMS"))
            );
            assert_eq!(
                verify_ddpid_ddpms(&desc, &id_bytes, &bytes[..129]),
                Err(DdpSpecError::TruncatedRecord("DDPMS"))
            );
            let mut tampered_id = id_bytes;
            tampered_id[20] ^= 0x01;
            assert_eq!(
                verify_ddpid_ddpms(&desc, &tampered_id, &bytes),
                Err(DdpSpecError::ChecksumMismatch {
                    filename: "DDPID".to_string(),
                })
            );
        }
    }
}

#[test]
fn pq_flags_cd_text_multiblock_and_artifacts_tamper_boundaries() {
    let t1 = build_track(
        1,
        None,
        0,
        150,
        300,
        true,
        true,
        "长标题测试超过十二个字节的多包编码",
    );
    let t2 = build_track(
        2,
        Some("CNAB12600009"),
        t1.end_frame,
        0,
        300,
        false,
        false,
        "",
    );
    let desc = DdpPackageDescriptor {
        ddp_version: DDP_VERSION_STRING.to_string(),
        catalog_upc_ean: Some("4006381333931".to_string()),
        album_cd_text: CdTextEntry::default(),
        total_disc_frames: t2.end_frame,
        image_filename: "MASTER.BIN".to_string(),
        tracks: vec![t1, t2],
        file_crc32: BTreeMap::new(),
        file_md5_hex: BTreeMap::new(),
    };

    let pq = encode_ddppq(&desc);
    assert!(pq.is_ok());
    if let Ok(bytes) = pq {
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("PQ 00 01 01 00:00:00"));
        assert!(text.contains("PQ 01 00 31 00:00:00"));
        assert!(text.contains("PQ 01 01 31 00:02:00"));
        assert!(!text.contains("PQ 02 00"));
        assert!(text.contains("PQ 02 01 01 00:06:00 CNAB12600009"));
        assert!(text.contains("PQ AA 01 01 00:10:00"));
    }

    let cd_text = encode_cd_text(&desc);
    assert!(cd_text.is_ok());
    if let Ok(mut bytes) = cd_text {
        assert!(bytes.len() > CD_TEXT_PACK_BYTES * 15);
        assert_eq!(bytes.len() % CD_TEXT_PACK_BYTES, 0);
        assert_eq!(verify_cd_text_crc(&bytes), Ok(()));
        assert_eq!(
            verify_cd_text_crc(&[]),
            Err(DdpSpecError::TruncatedRecord("CDTEXT.BIN"))
        );
        assert_eq!(
            verify_cd_text_crc(&bytes[..CD_TEXT_PACK_BYTES - 1]),
            Err(DdpSpecError::TruncatedRecord("CDTEXT.BIN"))
        );
        bytes[CD_TEXT_PACK_BYTES - 1] ^= 0x01;
        assert_eq!(
            verify_cd_text_crc(&bytes),
            Err(DdpSpecError::ChecksumMismatch {
                filename: "CDTEXT.BIN".to_string(),
            })
        );
    }

    let artifacts = encode_ddp_artifacts(&desc);
    assert!(artifacts.is_ok());
    if let Ok(clean) = artifacts {
        assert_eq!(verify_ddp_artifacts(&desc, &clean), Ok(()));
        let mut wrong_ms_len = clean.clone();
        wrong_ms_len.ddpms_bytes.truncate(DDPMS_RECORD_BYTES * 2);
        assert!(verify_ddp_artifacts(&desc, &wrong_ms_len).is_err());

        let mut wrong_pq = clean.clone();
        wrong_pq.ddppq_bytes[0] ^= 0x01;
        assert_eq!(
            verify_ddp_artifacts(&desc, &wrong_pq),
            Err(DdpSpecError::ChecksumMismatch {
                filename: "DDPPQ".to_string(),
            })
        );

        let mut wrong_tx = clean.clone();
        let mut valid_other_pack = vec![0u8; CD_TEXT_PACK_BYTES];
        let crc = crc16_ccitt(&valid_other_pack[..16]);
        valid_other_pack[16..18].copy_from_slice(&crc.to_be_bytes());
        wrong_tx.cd_text_bytes = valid_other_pack;
        assert_eq!(
            verify_ddp_artifacts(&desc, &wrong_tx),
            Err(DdpSpecError::ChecksumMismatch {
                filename: "CDTEXT.BIN".to_string(),
            })
        );

        let mut bad_sum = clean;
        bad_sum.checksums_txt = bad_sum.checksums_txt.replace("CRC32=", "BAD=");
        assert!(verify_ddp_artifacts(&desc, &bad_sum).is_err());
    }
}

#[test]
fn spec_ext_codec_round_trips_empty_optional_fields_and_escaped_unicode() {
    let mut minimal = base_descriptor();
    minimal.catalog_upc_ean = None;
    minimal.album_cd_text = CdTextEntry::default();
    minimal.tracks[0].isrc = None;
    minimal.tracks[0].cd_text = CdTextEntry::default();
    minimal.tracks[1].isrc = None;
    minimal.tracks[1].cd_text = CdTextEntry::default();
    minimal.file_crc32.clear();
    minimal.file_md5_hex.clear();
    let encoded_min = encode_ddp_spec_ext(&minimal);
    assert_eq!(decode_ddp_spec_ext(&encoded_min), Ok(minimal));

    let mut rich = base_descriptor();
    rich.album_cd_text = CdTextEntry {
        title: "光影=回响|第一辑\\终章\n副标题".to_string(),
        performer: "无界\\乐团".to_string(),
        songwriter: "林=深".to_string(),
        composer: "陈|屿".to_string(),
        message: "第1行\r\n第2行".to_string(),
    };
    rich.tracks[0].cd_text.title = "序曲|a=b\\c\n\r".to_string();
    let encoded_rich = encode_ddp_spec_ext(&rich);
    assert_eq!(decode_ddp_spec_ext(&encoded_rich), Ok(rich));

    let upper_md5 = encoded_rich.replace(
        "900150983cd24fb0d6963f7d28e17f72",
        "900150983CD24FB0D6963F7D28E17F72",
    );
    let decoded_upper = decode_ddp_spec_ext(&upper_md5);
    assert!(decoded_upper.is_ok());
    if let Ok(desc) = decoded_upper {
        assert_eq!(
            desc.file_md5_hex.get("SD").map(String::as_str),
            Some("900150983cd24fb0d6963f7d28e17f72")
        );
    }
}

#[test]
fn spec_ext_decoder_rejects_all_malformed_and_invalid_inputs() {
    let valid = encode_ddp_spec_ext(&base_descriptor());
    let cases = [
        "".to_string(),
        "BAD_HEADER\n".to_string(),
        format!("{valid}\n"),
        valid.replace("version=2.00\n", ""),
        valid.replace("total_frames=1725\n", ""),
        valid.replace("image_filename=SD\n", ""),
        valid.replace("track_count=2\n", ""),
        valid.replace("track_count=2\n", "track_count=3\n"),
        valid.replace("album_title=晨曦之声", "album_title=abc\\"),
        valid.replace("album_title=晨曦之声", "album_title=abc\\x"),
        valid.replace("album_title=晨曦之声", "album_line_without_eq"),
        valid.replace("|1|0|序曲", "|2|0|序曲"),
        valid.replace("|1|0|序曲", "|1|0|序曲|extra"),
        valid.replace("|1|0|序曲", "|1|0"),
        valid.replace("crc32=SD|ABCD1234", "crc32=SD|ABCD1234\ncrc32=SD|ABCD1234"),
        valid.replace("crc32=SD|ABCD1234", "crc32=SD"),
        valid.replace("md5=SD|900150983cd24fb0d6963f7d28e17f72", "md5=SD|not_hex"),
        valid.replace(
            "md5=SD|900150983cd24fb0d6963f7d28e17f72",
            "md5=SD|900150983cd24fb0d6963f7d28e17f72\nmd5=SD|900150983cd24fb0d6963f7d28e17f72",
        ),
        valid.replace("upc=036000291452", "upc=036000291453"),
        valid.replace("image_filename=SD", "image_filename=../SD"),
        format!("{valid}extra_key=1\n"),
        valid.replace("album_message=母带验收测试版", "album_message=bad\\"),
    ];
    for case in cases {
        assert_ne!(case, valid);
        assert!(decode_ddp_spec_ext(&case).is_err());
    }
    let bad_pipe_tail = format!(
        "{}track=3||0|1725|1725|2025|0|0|a|b|c|d|e\\\n",
        valid.replace("track_count=2", "track_count=3")
    );
    assert!(decode_ddp_spec_ext(&bad_pipe_tail).is_err());
}

#[test]
fn all_error_variants_format_in_chinese() {
    let errors = [
        DdpSpecError::InvalidUpcEanCheckDigit("1".to_string()),
        DdpSpecError::InvalidIsrcFormat("2".to_string()),
        DdpSpecError::DuplicateIsrc("3".to_string()),
        DdpSpecError::InvalidVersion("4".to_string()),
        DdpSpecError::InvalidTrackOrder(5),
        DdpSpecError::EmptyTracks,
        DdpSpecError::TooManyTracks(100),
        DdpSpecError::TrackTooShort {
            track_number: 1,
            frames: 10,
        },
        DdpSpecError::InvalidFirstTrackPreGap(1),
        DdpSpecError::InvalidFrameRange { track_number: 1 },
        DdpSpecError::DiscCapacityExceeded(400_000),
        DdpSpecError::InvalidImageFilename("bad".to_string()),
        DdpSpecError::InvalidRedBookTime,
        DdpSpecError::ChecksumMismatch {
            filename: "SD".to_string(),
        },
        DdpSpecError::TruncatedRecord("DDPID"),
        DdpSpecError::DecodeFailed("测试".to_string()),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
