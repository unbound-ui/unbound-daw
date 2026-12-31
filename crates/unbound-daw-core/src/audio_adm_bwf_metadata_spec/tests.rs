use super::{
    AdmBwfError, BextHeader, BextLoudness, BwfDate, BwfTime, BwfTimeReference, ChnaChunk,
    ChnaTrackEntry, ChunkFourCc, ChunkHeader, Ds64Chunk, parse_axml_summary,
    validate_adm_bwf_container,
};

fn sample_bext_v2() -> BextHeader {
    BextHeader {
        version: 2,
        description: "Broadcast Master".to_string(),
        originator: "UnboundDAW".to_string(),
        originator_reference: "UBDAW20261231001".to_string(),
        origination_date: BwfDate {
            year: 2026,
            month: 12,
            day: 31,
        },
        origination_time: BwfTime {
            hour: 14,
            minute: 30,
            second: 15,
        },
        time_reference: BwfTimeReference {
            sample_offset: 48_000 * 3_600,
            sample_rate_hz: 48_000,
        },
        umid: vec![0xAB; 32],
        loudness: Some(BextLoudness {
            loudness_value: -2_300,
            loudness_range: 650,
            max_true_peak_level: -120,
            max_momentary_loudness: -1_800,
            max_short_term_loudness: -2_000,
        }),
        coding_history: "A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\n".to_string(),
    }
}

fn build_chna_bytes(num_tracks: u16, entries: &[(u16, &str, &str, &str)]) -> Vec<u8> {
    let num_uids = entries.len() as u16;
    let mut out = Vec::with_capacity(4 + entries.len() * 40);
    out.extend_from_slice(&num_tracks.to_le_bytes());
    out.extend_from_slice(&num_uids.to_le_bytes());
    for (idx, uid, at_id, ap_id) in entries {
        let mut rec = [0u8; 40];
        rec[0..2].copy_from_slice(&idx.to_le_bytes());
        rec[2..2 + uid.len()].copy_from_slice(uid.as_bytes());
        rec[14..14 + at_id.len()].copy_from_slice(at_id.as_bytes());
        rec[28..28 + ap_id.len()].copy_from_slice(ap_id.as_bytes());
        out.extend_from_slice(&rec);
    }
    out
}

#[test]
fn bext_v2_roundtrip_and_ebu_r128() {
    let original = sample_bext_v2();
    let encoded = original.encode_bytes();
    assert!(encoded.is_ok());
    let bytes = encoded.unwrap_or_default();
    assert!(bytes.len() > 602);
    let decoded = BextHeader::parse_bytes(&bytes, 48_000);
    assert_eq!(decoded, Ok(original.clone()));
    assert_eq!(
        original.loudness.map(|l| l.is_within_ebu_r128()),
        Some(true)
    );
}

#[test]
fn bext_rejects_bad_version_and_length() {
    let short = vec![0u8; 100];
    assert!(matches!(
        BextHeader::parse_bytes(&short, 48_000),
        Err(AdmBwfError::InvalidBextLength {
            actual: 100,
            expected_min: 602
        })
    ));

    let mut raw = sample_bext_v2().encode_bytes().unwrap_or_default();
    raw[346..348].copy_from_slice(&9u16.to_le_bytes());
    assert!(matches!(
        BextHeader::parse_bytes(&raw, 48_000),
        Err(AdmBwfError::InvalidBextVersion { version: 9 })
    ));
}

#[test]
fn date_and_time_validation_covers_leap_years() {
    assert_eq!(
        BwfDate::parse("2024-02-29"),
        Ok(BwfDate {
            year: 2024,
            month: 2,
            day: 29
        })
    );
    assert!(matches!(
        BwfDate::parse("2025-02-29"),
        Err(AdmBwfError::InvalidOriginationDate { .. })
    ));
    assert_eq!(
        BwfTime::parse("23:59:59"),
        Ok(BwfTime {
            hour: 23,
            minute: 59,
            second: 59
        })
    );
    assert!(matches!(
        BwfTime::parse("24:00:00"),
        Err(AdmBwfError::InvalidOriginationTime { .. })
    ));
}

#[test]
fn time_reference_conversions_and_deltas() {
    let tr_a = BwfTimeReference::new(48_000 * 3_661 + 24_000, 48_000);
    assert!(tr_a.is_ok());
    let a = tr_a.unwrap_or(BwfTimeReference {
        sample_offset: 0,
        sample_rate_hz: 48_000,
    });
    assert!((a.to_seconds_f64() - 3_661.5).abs() < 1e-6);
    assert_eq!(a.to_nanos(), Ok(3_661_500_000_000u128));
    let parts = a.to_smpte_parts(24);
    assert!(parts.is_ok());
    let tc = parts.unwrap_or(super::TimecodeParts {
        hours: 0,
        minutes: 0,
        seconds: 0,
        frames: 0,
    });
    assert_eq!(tc.hours, 1);
    assert_eq!(tc.minutes, 1);
    assert_eq!(tc.seconds, 1);
    assert_eq!(tc.frames, 12);

    let b = BwfTimeReference::from_seconds(3_660.5, 48_000);
    assert!(b.is_ok());
    assert_eq!(a.delta_samples(&b.unwrap_or(a)), Ok(48_000i128));

    let mismatch = BwfTimeReference::new(44_100, 44_100);
    assert!(mismatch.is_ok());
    assert!(matches!(
        a.delta_samples(&mismatch.unwrap_or(a)),
        Err(AdmBwfError::SampleRateMismatch {
            left_hz: 48_000,
            right_hz: 44_100
        })
    ));

    assert!(matches!(
        BwfTimeReference::new(48_000 * 86_400, 48_000),
        Err(AdmBwfError::InvalidTimeReference { .. })
    ));
}

#[test]
fn chna_parse_and_validation() {
    let raw = build_chna_bytes(
        2,
        &[
            (1, "ATU_00000001", "AT_00010001_01", "AP_00010002"),
            (2, "ATU_00000002", "AT_00010002_01", "AP_00010002"),
        ],
    );
    let parsed = ChnaChunk::parse_bytes(&raw, 2);
    assert!(parsed.is_ok());
    let chna = parsed.unwrap_or(ChnaChunk {
        num_tracks: 0,
        num_uids: 0,
        entries: Vec::new(),
    });
    assert_eq!(chna.entries.len(), 2);

    let dup = build_chna_bytes(
        2,
        &[
            (1, "ATU_00000001", "AT_00010001_01", "AP_00010002"),
            (1, "ATU_00000002", "AT_00010002_01", "AP_00010002"),
        ],
    );
    assert!(matches!(
        ChnaChunk::parse_bytes(&dup, 2),
        Err(AdmBwfError::DuplicateTrackIndex { track_index: 1 })
    ));

    let bad_entry = ChnaTrackEntry {
        track_index: 1,
        uid: "BAD_00000001".to_string(),
        track_format_id: "AT_00010001_01".to_string(),
        pack_format_id: "AP_00010002".to_string(),
    };
    assert!(matches!(
        bad_entry.validate(2),
        Err(AdmBwfError::InvalidAdmUid { field: "uid", .. })
    ));
}

#[test]
fn ds64_parse_and_container_validation() {
    let mut raw = vec![0u8; 40];
    raw[0..8].copy_from_slice(&4_096u64.to_le_bytes());
    raw[8..16].copy_from_slice(&2_048u64.to_le_bytes());
    raw[16..24].copy_from_slice(&512u64.to_le_bytes());
    raw[24..28].copy_from_slice(&1u32.to_le_bytes());
    raw[28..32].copy_from_slice(b"data");
    raw[32..40].copy_from_slice(&2_048u64.to_le_bytes());

    let parsed = Ds64Chunk::parse_bytes(&raw);
    assert!(parsed.is_ok());
    let ds64 = parsed.unwrap_or(Ds64Chunk {
        riff_size: 0,
        data_size: 0,
        sample_count: 0,
        table_entries: Vec::new(),
    });
    assert_eq!(ds64.table_entries.len(), 1);
    assert_eq!(ds64.validate(4_096), Ok(()));
    assert!(matches!(
        ds64.validate(1_024),
        Err(AdmBwfError::InvalidDs64Header { .. })
    ));
}

#[test]
fn full_adm_bwf_container_cross_check() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?><ebuCoreMain><audioFormatExtended><audioPackFormat audioPackFormatID="AP_00010002"/><audioTrackFormat audioTrackFormatID="AT_00010001_01"/><audioTrackFormat audioTrackFormatID="AT_00010002_01"/><audioTrackUID UID="ATU_00000001"/><audioTrackUID UID="ATU_00000002"/></audioFormatExtended></ebuCoreMain>"#;
    let summary_res = parse_axml_summary(xml);
    assert!(summary_res.is_ok());
    let summary = summary_res.unwrap_or(super::AdmXmlSummary {
        programme_ids: std::collections::BTreeSet::new(),
        content_ids: std::collections::BTreeSet::new(),
        object_ids: std::collections::BTreeSet::new(),
        pack_format_ids: std::collections::BTreeSet::new(),
        track_format_ids: std::collections::BTreeSet::new(),
        track_uid_ids: std::collections::BTreeSet::new(),
    });

    let chna_raw = build_chna_bytes(
        2,
        &[
            (1, "ATU_00000001", "AT_00010001_01", "AP_00010002"),
            (2, "ATU_00000002", "AT_00010002_01", "AP_00010002"),
        ],
    );
    let chna = ChnaChunk::parse_bytes(&chna_raw, 2).unwrap_or(ChnaChunk {
        num_tracks: 0,
        num_uids: 0,
        entries: Vec::new(),
    });
    let bext = sample_bext_v2();
    let chunks = vec![
        ChunkHeader {
            fourcc: ChunkFourCc::fmt_(),
            data_offset: 12,
            data_size: 40,
        },
        ChunkHeader {
            fourcc: ChunkFourCc::bext(),
            data_offset: 60,
            data_size: 642,
        },
        ChunkHeader {
            fourcc: ChunkFourCc::chna(),
            data_offset: 710,
            data_size: 84,
        },
        ChunkHeader {
            fourcc: ChunkFourCc::axml(),
            data_offset: 802,
            data_size: 320,
        },
        ChunkHeader {
            fourcc: ChunkFourCc::data(),
            data_offset: 1_130,
            data_size: 2_000,
        },
    ];

    let report = validate_adm_bwf_container(
        4_096,
        false,
        48_000,
        2,
        &chunks,
        Some(&bext),
        Some(&chna),
        None,
        Some(&summary),
    );
    assert!(report.is_ok());
    let ok_report = report.unwrap_or(super::AdmBwfContainerReport {
        is_rf64: false,
        chunk_count: 0,
        sample_rate_hz: 0,
        num_channels: 0,
        has_bext: false,
        has_adm: false,
        ebu_r128_compliant: None,
        total_adm_tracks: 0,
    });
    assert!(ok_report.has_adm);
    assert!(ok_report.has_bext);
    assert_eq!(ok_report.ebu_r128_compliant, Some(true));
    assert_eq!(ok_report.total_adm_tracks, 2);

    let broken_xml = r#"<?xml version="1.0"?><ebuCoreMain><audioFormatExtended/></ebuCoreMain>"#;
    let broken_summary = parse_axml_summary(broken_xml).unwrap_or(summary);
    assert!(matches!(
        validate_adm_bwf_container(
            4_096,
            false,
            48_000,
            2,
            &chunks,
            Some(&bext),
            Some(&chna),
            None,
            Some(&broken_summary),
        ),
        Err(AdmBwfError::MissingAdmReference {
            kind: "trackUID",
            ..
        })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = AdmBwfError::InvalidSampleRate {
        sample_rate_hz: 123,
    };
    let msg = err.to_string();
    assert!(msg.contains("采样率"));
    assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
}
