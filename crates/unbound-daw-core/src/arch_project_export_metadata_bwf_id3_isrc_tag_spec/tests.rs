use super::*;

#[test]
fn isrc_parse_normalize_and_reject_invalid() {
    let code = IsrcCode::parse("us-rc1-24-00042").is_ok();
    assert!(code);
    let parsed = match IsrcCode::parse("cn-a01-26-12345") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(parsed.format_compact(), "CNA012612345");
    assert_eq!(parsed.format_hyphenated(), "CN-A01-26-12345");
    assert_eq!(parsed.country_code(), "CN");
    assert_eq!(parsed.registrant_code(), "A01");
    assert_eq!(parsed.year_code(), "26");
    assert_eq!(parsed.designation_code(), "12345");

    let compact = IsrcCode::parse("GBAYE0601498");
    assert!(compact.is_ok());

    let bad_len = IsrcCode::parse("CN-A01-26-12");
    assert!(bad_len.is_err());
    if let Err(err) = bad_len {
        assert!(err.message_zh().contains("12 位"));
    }

    let bad_country = IsrcCode::parse("12-A01-26-12345");
    assert!(bad_country.is_err());
    if let Err(err) = bad_country {
        assert!(err.message_zh().contains("英文字母"));
    }

    let bad_designation = IsrcCode::parse("CN-A01-26-1234A");
    assert!(bad_designation.is_err());
}

#[test]
fn upc_and_ean13_check_digit_validation() {
    let upc = match UpcCode::parse("036000291452") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(upc.kind(), UpcKind::UpcA);
    assert_eq!(upc.check_digit(), 2);
    assert_eq!(upc.to_ean13(), "0036000291452");

    let ean = match UpcCode::parse("4006381-333931") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(ean.kind(), UpcKind::Ean13);
    assert_eq!(ean.format_digits(), "4006381333931");

    let bad_check = UpcCode::parse("036000291453");
    assert!(bad_check.is_err());
    if let Err(err) = bad_check {
        assert!(err.message_zh().contains("校验位错误"));
    }

    assert_eq!(
        compute_gs1_check_digit(&[0, 3, 6, 0, 0, 0, 2, 9, 1, 4, 5]),
        2
    );
}

#[test]
fn bwf_bext_date_time_and_time_reference() {
    assert!(OriginationDate::parse("2024-02-29").is_ok());
    assert!(OriginationDate::parse("2025-02-29").is_err());
    assert!(OriginationDate::parse("2026-13-01").is_err());

    let time = match OriginationTime::parse("01:02:03") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(time.seconds_since_midnight(), 3723);

    let tr = match TimeReference::from_origination_time(time, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let reconstructed = match TimeReference::from_parts(tr.low(), tr.high(), 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(reconstructed.sample_count, 3723 * 48_000);
    let smpte = match tr.to_smpte_non_drop(25) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(smpte, "01:02:03:00");
    assert!(TimeReference::new(0, 0).is_err());
}

#[test]
fn bwf_bext_binary_serialization_layout() {
    let umid = match BwfBextSpec::parse_umid_hex(&"01".repeat(32)) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let date = match OriginationDate::parse("2027-01-02") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let time = match OriginationTime::parse("10:00:00") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let tr = match TimeReference::from_parts(0x1234_5678, 0x0000_0001, 48_000) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let spec = BwfBextSpec {
        description: "Master Bounce".to_string(),
        originator: "UnboundDAW".to_string(),
        originator_reference: "REF0001".to_string(),
        origination_date: date,
        origination_time: time,
        time_reference: tr,
        version: 2,
        umid,
        loudness: Some(BextLoudnessSpec {
            loudness_value: -1400,
            loudness_range: 650,
            max_true_peak_level: -100,
            max_momentary_loudness: -900,
            max_short_term_loudness: -1100,
        }),
        coding_history: "A=PCM,F=48000,W=24\nT=UnboundDAW".to_string(),
    };
    let bytes = match spec.serialize_chunk_bytes() {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(&bytes[0..13], b"Master Bounce");
    assert_eq!(&bytes[256..266], b"UnboundDAW");
    assert_eq!(&bytes[320..330], b"2027-01-02");
    assert_eq!(&bytes[330..338], b"10:00:00");
    assert_eq!(&bytes[338..342], &0x1234_5678u32.to_le_bytes());
    assert_eq!(&bytes[342..346], &0x0000_0001u32.to_le_bytes());
    assert_eq!(&bytes[346..348], &2u16.to_le_bytes());
    assert_eq!(bytes[348], 0x01);
    assert_eq!(&bytes[412..414], &(-1400i16).to_le_bytes());
    assert!(bytes.len() > 602);
    let history = &bytes[602..];
    assert!(history.windows(2).any(|w| w == b"\r\n"));
}

#[test]
fn truncation_policies_and_utf8_safety() {
    let text = "你好世界Hello";
    let rejected = apply_truncation(TagFormat::Id3v24, "TIT2", text, 6, TruncationPolicy::Reject);
    assert!(rejected.is_err());

    let (utf8_cut, ev) = match apply_truncation(
        TagFormat::Id3v24,
        "TIT2",
        text,
        7,
        TruncationPolicy::TruncateUtf8Chars,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(utf8_cut, "你好");
    assert!(ev.is_some());

    let (ellipsis_cut, ev2) = match apply_truncation(
        TagFormat::VorbisComment,
        "TITLE",
        text,
        9,
        TruncationPolicy::TruncateWithEllipsis,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(ellipsis_cut, "你好...");
    assert!(ev2.is_some());

    let sanitized = match sanitize_ascii_value(
        "description",
        "Track 一号",
        AsciiSanitizePolicy::ReplaceWithQuestionMark,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    assert_eq!(sanitized, "Track ??");
}

#[test]
fn full_mapping_report_and_deterministic_digest() {
    let mut meta = match ProjectExportMetadata::minimal("夜航交响") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    meta.artist = Some("Unbound Orchestra".to_string());
    meta.album = Some("Live 2027".to_string());
    meta.track_number = Some(2);
    meta.track_total = Some(10);
    meta.disc_number = Some(1);
    meta.disc_total = Some(2);
    meta.bpm = Some(124);
    meta.language = Some("zho".to_string());
    meta.isrc = IsrcCode::parse("CN-A01-27-00001").ok();
    meta.upc = UpcCode::parse("036000291452").ok();
    meta.project_name = Some("NightFlight".to_string());
    meta.scene = Some("S01".to_string());
    meta.take = Some("T03".to_string());
    meta.circled = Some(true);
    meta.custom_tags
        .insert("master_engineer".to_string(), "Peng".to_string());

    let policy = ExportMetadataPolicy {
        hyphenate_isrc: true,
        promote_upc_to_ean13: true,
        ..ExportMetadataPolicy::default()
    };

    let report_a = match build_export_metadata_report(&meta, &policy) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let report_b = match build_export_metadata_report(&meta, &policy) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };

    assert_eq!(report_a.digest, report_b.digest);
    assert!(report_a.digest.starts_with("bwfmeta-v1:"));
    assert_eq!(report_a.digest.len(), 27);

    if let Some(id3) = report_a.formats.get(&TagFormat::Id3v24) {
        assert_eq!(id3.tags.get("TIT2").map(String::as_str), Some("夜航交响"));
        assert_eq!(id3.tags.get("TRCK").map(String::as_str), Some("2/10"));
        assert_eq!(id3.tags.get("TPOS").map(String::as_str), Some("1/2"));
        assert_eq!(
            id3.tags.get("TSRC").map(String::as_str),
            Some("CN-A01-27-00001")
        );
        assert_eq!(
            id3.tags.get("TXXX:UPC").map(String::as_str),
            Some("0036000291452")
        );
        assert_eq!(
            id3.tags.get("TXXX:MASTER_ENGINEER").map(String::as_str),
            Some("Peng")
        );
    } else {
        assert!(report_a.formats.contains_key(&TagFormat::Id3v24));
    }

    if let Some(vorbis) = report_a.formats.get(&TagFormat::VorbisComment) {
        assert_eq!(
            vorbis.tags.get("TRACKNUMBER").map(String::as_str),
            Some("2")
        );
        assert_eq!(
            vorbis.tags.get("TRACKTOTAL").map(String::as_str),
            Some("10")
        );
        assert_eq!(
            vorbis.tags.get("ISRC").map(String::as_str),
            Some("CN-A01-27-00001")
        );
    } else {
        assert!(report_a.formats.contains_key(&TagFormat::VorbisComment));
    }

    if let Some(ixml) = report_a.formats.get(&TagFormat::Ixml) {
        assert_eq!(
            ixml.tags.get("BWFXML/PROJECT").map(String::as_str),
            Some("NightFlight")
        );
        assert_eq!(
            ixml.tags.get("BWFXML/CIRCLED").map(String::as_str),
            Some("TRUE")
        );
    } else {
        assert!(report_a.formats.contains_key(&TagFormat::Ixml));
    }

    assert!(report_a.total_warnings >= 1);
}

#[test]
fn validation_rejects_bad_track_and_custom_key() {
    let mut meta = match ProjectExportMetadata::minimal("Test") {
        Ok(v) => v,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    meta.track_number = Some(5);
    meta.track_total = Some(3);
    let err = build_export_metadata_report(&meta, &ExportMetadataPolicy::default());
    assert!(err.is_err());

    meta.track_number = Some(1);
    meta.custom_tags
        .insert("bad key!".to_string(), "v".to_string());
    let err2 = build_export_metadata_report(&meta, &ExportMetadataPolicy::default());
    assert!(err2.is_err());
}
