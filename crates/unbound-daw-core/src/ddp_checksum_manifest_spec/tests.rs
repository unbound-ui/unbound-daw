use std::collections::BTreeMap;

use super::{
    AuditSeverity, DDP_FILE_CDTEXT, DDP_FILE_ID, DDP_FILE_IMAGE, DDP_FILE_MS, DDP_FILE_PQ,
    DDP_ID_SIZE, DDP_SPEC_VERSION, MsfTimecode, RED_BOOK_SECTOR_BYTES, TamperKind,
    TrackIndexBoundary, audit_album_boundaries, build_ddp_manifest, canonical_manifest_json,
    compute_gs1_check_digit, crc32_ieee, fnv1a_64, format_isrc_hyphenated, sha256_hex,
    validate_isrc, validate_upc_ean, verify_ddp_manifest,
};

fn sample_tracks() -> Vec<TrackIndexBoundary> {
    vec![
        TrackIndexBoundary {
            track_number: 1,
            isrc: "CN-A01-26-00001".to_string(),
            index_00: MsfTimecode {
                minutes: 0,
                seconds: 0,
                frames: 0,
            },
            index_01: MsfTimecode {
                minutes: 0,
                seconds: 2,
                frames: 0,
            },
            track_end: MsfTimecode {
                minutes: 3,
                seconds: 10,
                frames: 0,
            },
            has_explicit_pregap: true,
        },
        TrackIndexBoundary {
            track_number: 2,
            isrc: "CNA012600002".to_string(),
            index_00: MsfTimecode {
                minutes: 3,
                seconds: 10,
                frames: 0,
            },
            index_01: MsfTimecode {
                minutes: 3,
                seconds: 12,
                frames: 0,
            },
            track_end: MsfTimecode {
                minutes: 6,
                seconds: 40,
                frames: 0,
            },
            has_explicit_pregap: true,
        },
    ]
}

fn sample_payloads() -> BTreeMap<String, Vec<u8>> {
    let mut map = BTreeMap::new();
    map.insert(DDP_FILE_ID.to_string(), vec![b'D'; DDP_ID_SIZE]);
    map.insert(DDP_FILE_MS.to_string(), b"DDPMS_RECORD_V200".to_vec());
    map.insert(DDP_FILE_PQ.to_string(), b"PQDESCR_TRACK_MAP".to_vec());
    map.insert(DDP_FILE_CDTEXT.to_string(), vec![0x80, 0x00, 0x00, 0x01]);
    map.insert(
        DDP_FILE_IMAGE.to_string(),
        vec![0x11; RED_BOOK_SECTOR_BYTES as usize],
    );
    map
}

#[test]
fn msf_roundtrip_and_parsing() {
    let t = MsfTimecode::new(12, 34, 56).ok();
    assert_eq!(
        t,
        Some(MsfTimecode {
            minutes: 12,
            seconds: 34,
            frames: 56
        })
    );
    let tc = MsfTimecode {
        minutes: 12,
        seconds: 34,
        frames: 56,
    };
    let frames = tc.to_frames();
    assert_eq!(MsfTimecode::from_frames(frames).ok(), Some(tc));
    assert_eq!(tc.format_msf(), "12:34:56");
    assert_eq!(MsfTimecode::parse_msf(" 12:34:56 ").ok(), Some(tc));
    assert_eq!(tc.to_samples(), (frames as u64) * 588);
    assert_eq!(tc.to_sector_byte_offset(), (frames as u64) * 2_352);
    assert!(MsfTimecode::new(0, 60, 0).is_err());
    assert!(MsfTimecode::new(0, 0, 75).is_err());
    assert!(MsfTimecode::new(100, 0, 0).is_err());
    assert!(MsfTimecode::parse_msf("1:23:45").is_err());
    assert!(tc.checked_add_frames(19).is_ok());
    assert!(
        MsfTimecode {
            minutes: 99,
            seconds: 59,
            frames: 74
        }
        .checked_add_frames(1)
        .is_err()
    );
}

#[test]
fn isrc_and_upc_ean_validation() {
    assert_eq!(
        validate_isrc("CN-A01-26-00001").ok().as_deref(),
        Some("CNA012600001")
    );
    assert_eq!(
        format_isrc_hyphenated("CNA012600001").ok().as_deref(),
        Some("CN-A01-26-00001")
    );
    assert!(validate_isrc("cn-a01-26-00001").is_err());
    assert!(validate_isrc("CN-A1-26-00001").is_err());
    assert!(validate_isrc("CN-A01-26-0000A").is_err());

    assert_eq!(compute_gs1_check_digit("03600029145").ok(), Some(2));
    assert_eq!(
        validate_upc_ean("036000291452").ok().as_deref(),
        Some("036000291452")
    );
    assert_eq!(
        validate_upc_ean("4006381-333931").ok().as_deref(),
        Some("4006381333931")
    );
    assert!(validate_upc_ean("036000291453").is_err());
    assert!(validate_upc_ean("12345").is_err());
}

#[test]
fn boundary_audit_accepts_valid_album_and_detects_violations() {
    let valid = sample_tracks();
    let report = audit_album_boundaries(&valid, MsfTimecode::STANDARD_CAPACITY_LAST).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert!(r.passed);
        assert_eq!(r.blocker_count, 0);
        assert_eq!(r.total_duration.format_msf(), "06:40:00");
    }

    let mut bad = sample_tracks();
    bad[0].index_01 = MsfTimecode {
        minutes: 0,
        seconds: 1,
        frames: 0,
    };
    bad[1].index_00 = MsfTimecode {
        minutes: 3,
        seconds: 9,
        frames: 74,
    };
    bad[1].isrc = bad[0].isrc.clone();
    bad[1].track_end = MsfTimecode {
        minutes: 3,
        seconds: 15,
        frames: 0,
    };
    let bad_report = audit_album_boundaries(&bad, MsfTimecode::STANDARD_CAPACITY_LAST).ok();
    assert!(bad_report.is_some());
    if let Some(r) = bad_report {
        assert!(!r.passed);
        let codes: Vec<&str> = r
            .issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Blocker)
            .map(|i| i.code.as_str())
            .collect();
        assert!(codes.contains(&"TRACK1_PREGAP_TOO_SHORT"));
        assert!(codes.contains(&"TRACK_OVERLAP"));
        assert!(codes.contains(&"DUPLICATE_ISRC"));
        assert!(codes.contains(&"TRACK_TOO_SHORT"));
    }
}

#[test]
fn crypto_primitives_match_standard_vectors() {
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(fnv1a_64(b""), 0xCBF2_9CE4_8422_2325);
}

#[test]
fn manifest_build_verify_and_tamper_detection() {
    let tracks = sample_tracks();
    let mut payloads = sample_payloads();
    let manifest_res = build_ddp_manifest(
        "4006381333931",
        &tracks,
        &payloads,
        Some("d41d8cd98f00b204e9800998ecf8427e"),
    );
    assert!(manifest_res.is_ok());
    let Ok(manifest) = manifest_res else {
        return;
    };
    assert_eq!(manifest.spec_version, DDP_SPEC_VERSION);
    assert_eq!(manifest.track_count, 2);
    assert!(canonical_manifest_json(&manifest).contains("\"manifest_digest_sha256\""));

    let intact_report = verify_ddp_manifest(&manifest, &payloads);
    assert!(intact_report.intact);
    assert!(intact_report.findings.is_empty());

    if let Some(image) = payloads.get_mut(DDP_FILE_IMAGE) {
        image[0] ^= 0xFF;
    }
    payloads.insert("EXTRA.BIN".to_string(), vec![1, 2, 3]);
    let mut tampered_manifest = manifest.clone();
    tampered_manifest.album_upc_ean = "036000291452".to_string();
    let tamper_report = verify_ddp_manifest(&tampered_manifest, &payloads);
    assert!(!tamper_report.intact);
    let kinds: Vec<TamperKind> = tamper_report.findings.iter().map(|f| f.kind).collect();
    assert!(kinds.contains(&TamperKind::Crc32Mismatch));
    assert!(kinds.contains(&TamperKind::Sha256Mismatch));
    assert!(kinds.contains(&TamperKind::UnexpectedFile));
    assert!(kinds.contains(&TamperKind::ManifestFnvMismatch));
    assert!(kinds.contains(&TamperKind::ManifestDigestMismatch));
}

#[test]
fn manifest_rejects_missing_file_and_bad_sizes() {
    let tracks = sample_tracks();
    let mut payloads = sample_payloads();
    payloads.remove(DDP_FILE_PQ);
    assert!(build_ddp_manifest("036000291452", &tracks, &payloads, None).is_err());

    let mut bad_id = sample_payloads();
    bad_id.insert(DDP_FILE_ID.to_string(), vec![0; 64]);
    assert!(build_ddp_manifest("036000291452", &tracks, &bad_id, None).is_err());

    let mut bad_img = sample_payloads();
    bad_img.insert(DDP_FILE_IMAGE.to_string(), vec![0; 1000]);
    assert!(build_ddp_manifest("036000291452", &tracks, &bad_img, None).is_err());

    let good_payloads = sample_payloads();
    assert!(build_ddp_manifest("036000291452", &tracks, &good_payloads, Some("not-md5")).is_err());
}
