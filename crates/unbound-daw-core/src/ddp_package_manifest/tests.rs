use std::collections::BTreeMap;

use crate::ddp_package_manifest::{
    CD_TEXT_PACK_BYTES, CdTextEntry, DDP_VERSION_STRING, DDPID_RECORD_BYTES, DDPMS_RECORD_BYTES,
    DdpPackageDescriptor, DdpSpecError, DdpTrackPqEntry, RedBookTime, crc16_ccitt, crc32_ieee,
    decode_ddp_spec_ext, decode_ddpid, encode_cd_text, encode_ddp_artifacts, encode_ddp_spec_ext,
    encode_ddpid, encode_ddpms, encode_ddppq, frames_to_red_book_time, md5_hex,
    red_book_time_to_frames, validate_descriptor, validate_isrc, validate_upc_ean,
    verify_cd_text_crc, verify_ddp_artifacts,
};

fn sample_descriptor() -> DdpPackageDescriptor {
    let mut file_crc32 = BTreeMap::new();
    file_crc32.insert("SD".to_string(), 0x1234_5678);
    let mut file_md5_hex = BTreeMap::new();
    file_md5_hex.insert(
        "SD".to_string(),
        "d41d8cd98f00b204e9800998ecf8427e".to_string(),
    );
    DdpPackageDescriptor {
        ddp_version: DDP_VERSION_STRING.to_string(),
        catalog_upc_ean: Some("036000291452".to_string()),
        album_cd_text: CdTextEntry {
            title: "晨曦之声".to_string(),
            performer: "无界乐团".to_string(),
            songwriter: "林深".to_string(),
            composer: "陈屿".to_string(),
            message: "母带发行测试版".to_string(),
        },
        total_disc_frames: 1800,
        image_filename: "SD".to_string(),
        tracks: vec![
            DdpTrackPqEntry {
                track_number: 1,
                isrc: Some("CNAB12600001".to_string()),
                pre_gap_frames: 150,
                index0_frame: 0,
                index1_frame: 150,
                end_frame: 900,
                copy_permitted: true,
                pre_emphasis: false,
                cd_text: CdTextEntry {
                    title: "序曲".to_string(),
                    performer: "无界乐团".to_string(),
                    songwriter: "林深".to_string(),
                    composer: "陈屿".to_string(),
                    message: "".to_string(),
                },
            },
            DdpTrackPqEntry {
                track_number: 2,
                isrc: Some("CNAB12600002".to_string()),
                pre_gap_frames: 75,
                index0_frame: 900,
                index1_frame: 975,
                end_frame: 1800,
                copy_permitted: false,
                pre_emphasis: true,
                cd_text: CdTextEntry {
                    title: "远航".to_string(),
                    performer: "无界乐团".to_string(),
                    songwriter: "林深".to_string(),
                    composer: "陈屿".to_string(),
                    message: "".to_string(),
                },
            },
        ],
        file_crc32,
        file_md5_hex,
    }
}

#[test]
fn upc_ean_validation_accepts_valid_and_rejects_bad_check_digit() {
    assert_eq!(validate_upc_ean("036000291452"), Ok(()));
    assert_eq!(validate_upc_ean("4006381333931"), Ok(()));
    assert!(matches!(
        validate_upc_ean("036000291453"),
        Err(DdpSpecError::InvalidUpcEanCheckDigit(_))
    ));
    assert!(matches!(
        validate_upc_ean("4006381333932"),
        Err(DdpSpecError::InvalidUpcEanCheckDigit(_))
    ));
    assert!(matches!(
        validate_upc_ean("12345"),
        Err(DdpSpecError::InvalidUpcEanCheckDigit(_))
    ));
    assert!(matches!(
        validate_upc_ean("03600029145A"),
        Err(DdpSpecError::InvalidUpcEanCheckDigit(_))
    ));
}

#[test]
fn isrc_validation_enforces_iso_3901_structure() {
    assert_eq!(validate_isrc("CNAB12600001"), Ok(()));
    assert_eq!(validate_isrc("USRC17607839"), Ok(()));
    assert!(matches!(
        validate_isrc("cnab12600001"),
        Err(DdpSpecError::InvalidIsrcFormat(_))
    ));
    assert!(matches!(
        validate_isrc("CN-AB1-26-00001"),
        Err(DdpSpecError::InvalidIsrcFormat(_))
    ));
    assert!(matches!(
        validate_isrc("12AB12600001"),
        Err(DdpSpecError::InvalidIsrcFormat(_))
    ));
}

#[test]
fn red_book_time_round_trip_and_bounds() {
    let time = RedBookTime {
        minutes: 79,
        seconds: 59,
        frames: 74,
    };
    let frames = red_book_time_to_frames(time);
    assert_eq!(frames, Ok(359_999));
    assert_eq!(frames_to_red_book_time(359_999), Ok(time));
    assert_eq!(time.format_mm_ss_ff(), "79:59:74");
    assert_eq!(
        RedBookTime::parse_mm_ss_ff("02:30:45"),
        Ok(RedBookTime {
            minutes: 2,
            seconds: 30,
            frames: 45,
        })
    );
    assert_eq!(
        red_book_time_to_frames(RedBookTime {
            minutes: 0,
            seconds: 60,
            frames: 0,
        }),
        Err(DdpSpecError::InvalidRedBookTime)
    );
    assert_eq!(
        red_book_time_to_frames(RedBookTime {
            minutes: 0,
            seconds: 0,
            frames: 75,
        }),
        Err(DdpSpecError::InvalidRedBookTime)
    );
    assert_eq!(
        frames_to_red_book_time(450_000),
        Err(DdpSpecError::InvalidRedBookTime)
    );
}

#[test]
fn crc32_ieee_matches_standard_vector_and_detects_flip() {
    let base = b"123456789";
    assert_eq!(crc32_ieee(base), 0xCBF4_3926);
    let mut flipped = base.to_vec();
    flipped[4] ^= 0x01;
    assert_ne!(crc32_ieee(&flipped), 0xCBF4_3926);
}

#[test]
fn md5_hex_matches_rfc1321_vectors() {
    assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(md5_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
    assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        md5_hex(b"message digest"),
        "f96b697d7cb7938d525a2f31aaf161d0"
    );
    assert_eq!(
        md5_hex(b"abcdefghijklmnopqrstuvwxyz"),
        "c3fcd3d76192e4007dfb496cca67e13b"
    );
}

#[test]
fn crc16_ccitt_is_deterministic_and_sensitive_to_single_bit() {
    let input = b"UNBOUND-CD-TEXT";
    let expected = crc16_ccitt(input);
    assert_eq!(crc16_ccitt(input), expected);
    let mut tampered = input.to_vec();
    tampered[0] ^= 0x80;
    assert_ne!(crc16_ccitt(&tampered), expected);
}

#[test]
fn ddpid_fixed_128_bytes_round_trip_and_truncation() {
    let desc = sample_descriptor();
    let encoded = encode_ddpid(&desc);
    assert!(encoded.is_ok());
    if let Ok(bytes) = encoded {
        assert_eq!(bytes.len(), DDPID_RECORD_BYTES);
        let parsed = decode_ddpid(&bytes);
        assert!(parsed.is_ok());
        if let Ok(header) = parsed {
            assert_eq!(header.ddp_version, "2.00");
            assert_eq!(header.upc_ean, "036000291452");
            assert_eq!(header.total_disc_frames, 1800);
            assert_eq!(header.track_count, 2);
        }
        assert_eq!(
            decode_ddpid(&bytes[..64]),
            Err(DdpSpecError::TruncatedRecord("DDPID"))
        );
    }
}

#[test]
fn ddpms_records_are_exact_128_byte_multiples() {
    let desc = sample_descriptor();
    let ms = encode_ddpms(&desc, 120, 360);
    assert!(ms.is_ok());
    if let Ok(bytes) = ms {
        assert_eq!(bytes.len(), DDPMS_RECORD_BYTES * 3);
        assert_eq!(&bytes[0..6], b"VVVMDA");
        assert_eq!(
            &bytes[DDPMS_RECORD_BYTES..DDPMS_RECORD_BYTES + 6],
            b"VVVMPQ"
        );
        assert_eq!(
            &bytes[DDPMS_RECORD_BYTES * 2..DDPMS_RECORD_BYTES * 2 + 6],
            b"VVVMTX"
        );
    }
}

#[test]
fn ddppq_contains_lead_in_indexes_and_lead_out() {
    let desc = sample_descriptor();
    let pq = encode_ddppq(&desc);
    assert!(pq.is_ok());
    if let Ok(bytes) = pq {
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("PQ 00 01 01 00:00:00"));
        assert!(text.contains("PQ 01 00 21 00:00:00 CNAB12600001"));
        assert!(text.contains("PQ 01 01 21 00:02:00 CNAB12600001"));
        assert!(text.contains("PQ 02 00 11 00:12:00 CNAB12600002"));
        assert!(text.contains("PQ 02 01 11 00:13:00 CNAB12600002"));
        assert!(text.contains("PQ AA 01 01 00:24:00"));
    }
}

#[test]
fn cd_text_packs_verify_crc_and_catch_single_bit_tamper() {
    let desc = sample_descriptor();
    let encoded = encode_cd_text(&desc);
    assert!(encoded.is_ok());
    if let Ok(mut bytes) = encoded {
        assert_eq!(bytes.len() % CD_TEXT_PACK_BYTES, 0);
        assert_eq!(verify_cd_text_crc(&bytes), Ok(()));
        bytes[5] ^= 0x04;
        assert_eq!(
            verify_cd_text_crc(&bytes),
            Err(DdpSpecError::ChecksumMismatch {
                filename: "CDTEXT.BIN".to_string(),
            })
        );
    }
}

#[test]
fn full_artifacts_round_trip_is_deterministic() {
    let desc = sample_descriptor();
    let first = encode_ddp_artifacts(&desc);
    let second = encode_ddp_artifacts(&desc);
    assert_eq!(first, second);
    if let Ok(artifacts) = first {
        assert_eq!(verify_ddp_artifacts(&desc, &artifacts), Ok(()));
        assert!(artifacts.checksums_txt.contains("DDPID CRC32="));
        assert!(artifacts.checksums_txt.contains("DDPMS CRC32="));
        assert!(artifacts.checksums_txt.contains("DDPPQ CRC32="));
        assert!(artifacts.checksums_txt.contains("CDTEXT.BIN CRC32="));
    }
}

#[test]
fn verify_ddp_artifacts_detects_single_bit_tamper_in_every_file() {
    let desc = sample_descriptor();
    let base = encode_ddp_artifacts(&desc);
    assert!(base.is_ok());
    if let Ok(clean) = base {
        let mut t_id = clean.clone();
        t_id.ddpid_bytes[10] ^= 0x01;
        assert!(verify_ddp_artifacts(&desc, &t_id).is_err());

        let mut t_ms = clean.clone();
        t_ms.ddpms_bytes[12] ^= 0x01;
        assert!(verify_ddp_artifacts(&desc, &t_ms).is_err());

        let mut t_pq = clean.clone();
        t_pq.ddppq_bytes[3] ^= 0x01;
        assert!(verify_ddp_artifacts(&desc, &t_pq).is_err());

        let mut t_tx = clean.clone();
        t_tx.cd_text_bytes[2] ^= 0x01;
        assert!(verify_ddp_artifacts(&desc, &t_tx).is_err());

        let mut t_sum = clean;
        t_sum
            .checksums_txt
            .push_str("EXTRA CRC32=00000000 MD5=d41d8cd98f00b204e9800998ecf8427e\n");
        assert!(verify_ddp_artifacts(&desc, &t_sum).is_err());
    }
}

#[test]
fn short_track_under_four_seconds_is_rejected() {
    let mut desc = sample_descriptor();
    desc.tracks[1].end_frame = desc.tracks[1].index1_frame + 299;
    assert_eq!(
        validate_descriptor(&desc),
        Err(DdpSpecError::TrackTooShort {
            track_number: 2,
            frames: 299,
        })
    );
}

#[test]
fn invalid_first_track_pregap_and_track_order_are_rejected() {
    let mut short_pregap = sample_descriptor();
    short_pregap.tracks[0].pre_gap_frames = 100;
    short_pregap.tracks[0].index1_frame = 100;
    assert_eq!(
        validate_descriptor(&short_pregap),
        Err(DdpSpecError::InvalidFirstTrackPreGap(100))
    );

    let mut bad_order = sample_descriptor();
    bad_order.tracks[1].track_number = 3;
    assert_eq!(
        validate_descriptor(&bad_order),
        Err(DdpSpecError::InvalidTrackOrder(3))
    );
}

#[test]
fn duplicate_isrc_and_path_traversal_image_name_are_rejected() {
    let mut dup_isrc = sample_descriptor();
    dup_isrc.tracks[1].isrc = Some("CNAB12600001".to_string());
    assert_eq!(
        validate_descriptor(&dup_isrc),
        Err(DdpSpecError::DuplicateIsrc("CNAB12600001".to_string()))
    );

    let mut bad_name = sample_descriptor();
    bad_name.image_filename = "../evil.bin".to_string();
    assert_eq!(
        validate_descriptor(&bad_name),
        Err(DdpSpecError::InvalidImageFilename(
            "../evil.bin".to_string()
        ))
    );
}

#[test]
fn disc_capacity_and_empty_tracks_are_rejected() {
    let mut empty = sample_descriptor();
    empty.tracks.clear();
    assert_eq!(validate_descriptor(&empty), Err(DdpSpecError::EmptyTracks));

    let mut over = sample_descriptor();
    over.total_disc_frames = 360_000;
    assert_eq!(
        validate_descriptor(&over),
        Err(DdpSpecError::DiscCapacityExceeded(360_000))
    );
}

#[test]
fn spec_ext_codec_round_trips_unicode_and_special_chars() {
    let mut desc = sample_descriptor();
    desc.album_cd_text.title = "光影=回响|第一辑\\终章\n副标题".to_string();
    desc.tracks[0].cd_text.message = "含\r\n换行与|竖线".to_string();
    let encoded = encode_ddp_spec_ext(&desc);
    let decoded = decode_ddp_spec_ext(&encoded);
    assert_eq!(decoded, Ok(desc));
}

#[test]
fn spec_ext_decoder_rejects_corrupted_payloads() {
    let desc = sample_descriptor();
    let valid = encode_ddp_spec_ext(&desc);
    assert!(decode_ddp_spec_ext("").is_err());
    assert!(decode_ddp_spec_ext("WRONG_HEADER\n").is_err());
    let mut with_unknown = valid.clone();
    with_unknown.push_str("unknown_field=123\n");
    assert!(decode_ddp_spec_ext(&with_unknown).is_err());
    let mut bad_version = valid.replace("version=2.00", "version=1.99");
    assert!(decode_ddp_spec_ext(&bad_version).is_err());
    bad_version.clear();
    let with_trailing = format!("{valid}\n");
    assert!(decode_ddp_spec_ext(&with_trailing).is_err());
}

#[test]
fn error_display_messages_are_non_empty_chinese() {
    let err = DdpSpecError::TrackTooShort {
        track_number: 3,
        frames: 120,
    };
    let text = err.to_string();
    assert!(!text.is_empty());
    assert!(text.contains("曲目"));
    assert!(text.contains("秒"));
}
