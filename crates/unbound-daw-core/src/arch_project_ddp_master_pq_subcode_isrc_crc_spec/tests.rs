use super::*;

#[test]
fn test_redbook_audio_format_and_frame_alignment() {
    assert!(validate_redbook_audio_format(44_100, 2, 16).is_ok());
    assert!(validate_redbook_audio_format(48_000, 2, 16).is_err());
    assert!(validate_redbook_audio_format(44_100, 1, 16).is_err());
    assert!(validate_redbook_audio_format(44_100, 2, 24).is_err());

    let aligned_exact = align_sample_to_frame(588 * 10, FrameAlignPolicy::RejectUnaligned);
    assert!(aligned_exact.is_ok());
    if let Ok(info) = aligned_exact {
        assert_eq!(info.aligned_frame, 10);
        assert_eq!(info.aligned_sample, 5_880);
        assert_eq!(info.delta_samples, 0);
        assert_eq!(info.padding_samples, 0);
    }

    assert!(align_sample_to_frame(588 * 10 + 1, FrameAlignPolicy::RejectUnaligned).is_err());

    let floor = align_sample_to_frame(600, FrameAlignPolicy::Floor);
    assert!(floor.is_ok());
    if let Ok(info) = floor {
        assert_eq!(info.aligned_frame, 1);
        assert_eq!(info.aligned_sample, 588);
        assert_eq!(info.delta_samples, -12);
    }

    let ceil = align_sample_to_frame(600, FrameAlignPolicy::Ceil);
    assert!(ceil.is_ok());
    if let Ok(info) = ceil {
        assert_eq!(info.aligned_frame, 2);
        assert_eq!(info.aligned_sample, 1_176);
        assert_eq!(info.padding_samples, 576);
    }

    let nearest_up = align_sample_to_frame(588 + 294, FrameAlignPolicy::Nearest);
    assert!(nearest_up.is_ok());
    if let Ok(info) = nearest_up {
        assert_eq!(info.aligned_frame, 2);
    }

    assert_eq!(calculate_audio_sector_bytes(150).ok(), Some(352_800));
    assert_eq!(samples_to_sector_bytes(588).ok(), Some(2_352));
    assert_eq!(validate_image_length(2_352 * 300).ok(), Some(300));
    assert!(validate_image_length(2_352 * 300 + 4).is_err());
}

#[test]
fn test_timecode_roundtrip_and_bounds() {
    let tc = CdTimecode::from_total_frames(75 * 62 + 12);
    assert!(tc.is_ok());
    if let Ok(val) = tc {
        assert_eq!(val.minutes, 1);
        assert_eq!(val.seconds, 2);
        assert_eq!(val.frames, 12);
        assert_eq!(val.format_msf(), "01:02:12");
        assert_eq!(val.to_total_frames(), 4_662);
        assert_eq!(val.to_sample_offset().ok(), Some(4_662 * 588));
        assert_eq!(CdTimecode::parse_msf("01:02:12").ok(), Some(val));
    }

    assert!(CdTimecode::new(0, 60, 0).is_err());
    assert!(CdTimecode::new(0, 0, 75).is_err());
    assert!(CdTimecode::parse_msf("1:02:12").is_err());
}

#[test]
fn test_isrc_and_ean_upc_validation() {
    let isrc = IsrcCode::parse("us-rc1-76-07839");
    assert!(isrc.is_ok());
    if let Ok(code) = isrc {
        assert_eq!(code.compact(), "USRC17607839");
        assert_eq!(code.hyphenated(), "US-RC1-76-07839");
        assert_eq!(code.country_code(), "US");
        assert_eq!(code.registrant_code(), "RC1");
        assert_eq!(code.year_code(), "76");
        assert_eq!(code.designation_code(), "07839");
    }

    assert!(IsrcCode::parse("12RC17607839").is_err());
    assert!(IsrcCode::parse("USRC1760783").is_err());
    assert!(IsrcCode::parse("USRC1760783A").is_err());

    assert_eq!(compute_ean13_check_digit("400638133393").ok(), Some(1));
    let ean = EanUpcCode::parse("4006381333931");
    assert!(ean.is_ok());
    if let Ok(code) = ean {
        assert_eq!(code.as_str(), "4006381333931");
        assert_eq!(code.check_digit(), 1);
    }

    let upca = EanUpcCode::parse("036000291452");
    assert!(upca.is_ok());
    if let Ok(code) = upca {
        assert_eq!(code.as_str(), "0036000291452");
    }

    assert!(EanUpcCode::parse("4006381333932").is_err());
    assert!(EanUpcCode::parse("12345").is_err());
}

#[test]
fn test_ddpid_ddpms_pqdescr_roundtrip() {
    let ean = EanUpcCode::parse("4006381333931");
    assert!(ean.is_ok());
    let isrc = IsrcCode::parse("CN-A01-26-00001");
    assert!(isrc.is_ok());

    if let (Ok(upc_val), Ok(isrc_val)) = (ean, isrc) {
        let ddpid = DdpIdRecord::new(Some(&upc_val), "UNBOUND-MASTER-01");
        let encoded_id = ddpid.encode_record();
        assert!(encoded_id.is_ok());
        if let Ok(bytes) = encoded_id {
            assert_eq!(bytes.len(), 128);
            let parsed = DdpIdRecord::parse_record(&bytes);
            assert_eq!(parsed.ok(), Some(ddpid));
        }

        let ddpms = DdpMsRecord::audio_stream("IMAGE.DAT", 150, 900, 1, 1, Some(&isrc_val));
        let encoded_ms = ddpms.encode_record();
        assert!(encoded_ms.is_ok());
        if let Ok(bytes) = encoded_ms {
            assert_eq!(bytes.len(), 128);
            let parsed = DdpMsRecord::parse_record(&bytes);
            assert_eq!(parsed.ok(), Some(ddpms));
        }

        let flags = PqSubcodeFlags {
            copy_permitted: true,
            pre_emphasis: false,
            four_channel: false,
            data_track: false,
        };
        let tc = CdTimecode::from_total_frames(150);
        assert!(tc.is_ok());
        if let Ok(tc_val) = tc {
            let pq = PqDescrRecord::from_timecode(
                "01",
                1,
                tc_val,
                flags,
                1,
                Some(&isrc_val),
                Some(&upc_val),
            );
            let encoded_pq = pq.encode_record();
            assert!(encoded_pq.is_ok());
            if let Ok(bytes) = encoded_pq {
                assert_eq!(bytes.len(), 64);
                let parsed = PqDescrRecord::parse_record(&bytes);
                assert_eq!(parsed.ok(), Some(pq));
                assert_eq!(flags.cb1_byte(1), 0x21);
            }
        }
    }
}

#[test]
fn test_crc32_ieee_known_vector() {
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32_hex(b"123456789"), "CBF43926");
}

#[test]
fn test_redbook_constraints_and_sub_indices() {
    let policy = MasterValidationPolicy::default();
    let short_pregap = [MasterTrackSpec {
        track_number: 1,
        title: String::from("Intro"),
        performer: String::from("Artist"),
        isrc: None,
        pregap_frames: 149,
        audio_frames: 300,
        sub_indices: Vec::new(),
        flags: PqSubcodeFlags::default(),
    }];
    assert!(matches!(
        build_ddp_master_package(
            "M1",
            None,
            &short_pregap,
            None,
            CdTextCharset::Ascii,
            CdTextLanguage::English,
            &policy,
        ),
        Err(DdpSpecError::Track1PregapTooShort { .. })
    ));

    let short_track = [MasterTrackSpec {
        track_number: 1,
        title: String::from("Short"),
        performer: String::from("Artist"),
        isrc: None,
        pregap_frames: 150,
        audio_frames: 299,
        sub_indices: Vec::new(),
        flags: PqSubcodeFlags::default(),
    }];
    assert!(matches!(
        build_ddp_master_package(
            "M2",
            None,
            &short_track,
            None,
            CdTextCharset::Ascii,
            CdTextLanguage::English,
            &policy,
        ),
        Err(DdpSpecError::TrackDurationTooShort { .. })
    ));

    let bad_sub_idx = [MasterTrackSpec {
        track_number: 1,
        title: String::from("BadIndex"),
        performer: String::from("Artist"),
        isrc: None,
        pregap_frames: 150,
        audio_frames: 600,
        sub_indices: vec![
            TrackIndex {
                index_number: 2,
                offset_frames_from_index01: 400,
            },
            TrackIndex {
                index_number: 3,
                offset_frames_from_index01: 300,
            },
        ],
        flags: PqSubcodeFlags::default(),
    }];
    assert!(matches!(
        build_ddp_master_package(
            "M3",
            None,
            &bad_sub_idx,
            None,
            CdTextCharset::Ascii,
            CdTextLanguage::English,
            &policy,
        ),
        Err(DdpSpecError::InvalidSubIndex { .. })
    ));
}

#[test]
fn test_cd_text_charset_enforcement() {
    let entries = [CdTextEntry::album("Album", "Artist")];
    let ok = build_cd_text_packs(&entries, CdTextCharset::Ascii, CdTextLanguage::English);
    assert!(ok.is_ok());

    let bad_ascii = [CdTextEntry::album("中文标题", "Artist")];
    let err = build_cd_text_packs(&bad_ascii, CdTextCharset::Ascii, CdTextLanguage::Chinese);
    assert!(matches!(
        err,
        Err(DdpSpecError::CdTextCharsetViolation { .. })
    ));

    let ok_cjk = build_cd_text_packs(&bad_ascii, CdTextCharset::MsJis, CdTextLanguage::Chinese);
    assert!(ok_cjk.is_ok());
}

#[test]
fn test_full_ddp_master_package_and_manifest_verify() {
    let upc = EanUpcCode::parse("4006381333931");
    let isrc1 = IsrcCode::parse("US-RC1-76-07839");
    let isrc2 = IsrcCode::parse("US-RC1-76-07840");
    assert!(upc.is_ok() && isrc1.is_ok() && isrc2.is_ok());

    if let (Ok(upc_val), Ok(i1), Ok(i2)) = (upc, isrc1, isrc2) {
        let tracks = [
            MasterTrackSpec {
                track_number: 1,
                title: String::from("Track One"),
                performer: String::from("Band A"),
                isrc: Some(i1),
                pregap_frames: 150,
                audio_frames: 1_500,
                sub_indices: vec![TrackIndex {
                    index_number: 2,
                    offset_frames_from_index01: 750,
                }],
                flags: PqSubcodeFlags::default(),
            },
            MasterTrackSpec {
                track_number: 2,
                title: String::from("Track Two"),
                performer: String::from("Band A"),
                isrc: Some(i2),
                pregap_frames: 150,
                audio_frames: 2_250,
                sub_indices: Vec::new(),
                flags: PqSubcodeFlags {
                    copy_permitted: true,
                    pre_emphasis: false,
                    four_channel: false,
                    data_track: false,
                },
            },
        ];
        let album = CdTextEntry::album("Demo Album", "Band A");
        let pkg = build_ddp_master_package(
            "DEMO-MASTER-2027",
            Some(&upc_val),
            &tracks,
            Some(&album),
            CdTextCharset::Iso8859_1,
            CdTextLanguage::English,
            &MasterValidationPolicy::default(),
        );
        assert!(pkg.is_ok());
        if let Ok(mut package) = pkg {
            assert_eq!(package.total_frames, 4_050);
            assert_eq!(package.total_audio_bytes, 4_050 * 2_352);
            assert!(package.verify_manifest().is_ok());
            assert!(
                package
                    .render_checksum_manifest()
                    .contains("MANIFEST_CRC32")
            );
            assert!(package.manifest.contains_key("DDPID"));
            assert!(package.manifest.contains_key("DDPMS"));
            assert!(package.manifest.contains_key("PQDESCR"));
            assert!(package.manifest.contains_key("CDTEXT.BIN"));

            package.ddpid_bytes[0] ^= 0xFF;
            assert!(matches!(
                package.verify_manifest(),
                Err(DdpSpecError::ManifestVerificationFailed { .. })
            ));
        }
    }
}
