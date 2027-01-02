use super::{
    BextChunk, BextValidationOptions, BextVersion, BwfBextError, CodingHistory, LoudnessMetrics,
    OriginationDate, OriginationTime, SmpteUmid, TimeReference, spot_to_timecode,
};

fn build_sample_umid(extended: bool) -> SmpteUmid {
    let mut bytes = [0u8; 64];
    bytes[0..6].copy_from_slice(&[0x06, 0x0A, 0x2B, 0x34, 0x01, 0x01]);
    bytes[6] = 0x01;
    bytes[7] = 0x05;
    bytes[16] = 0x13;
    bytes[31] = 0xAB;
    if extended {
        bytes[32] = 0x42;
        bytes[63] = 0xEF;
    }
    match SmpteUmid::from_bytes(&bytes) {
        Ok(umid) => umid,
        Err(err) => {
            assert!(false, "构造测试 UMID 失败：{err}");
            SmpteUmid::zero()
        }
    }
}

fn build_valid_v2_chunk() -> BextChunk {
    let date = match OriginationDate::parse("2026-02-28") {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "日期解析失败：{err}");
            OriginationDate {
                year: 2026,
                month: 2,
                day: 28,
            }
        }
    };
    let time = match OriginationTime::parse("14:35:09") {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "时间解析失败：{err}");
            OriginationTime {
                hour: 14,
                minute: 35,
                second: 9,
            }
        }
    };
    let history = match CodingHistory::parse(
        b"A=PCM,F=48000,W=24,M=stereo,T=UnboundDAW\r\nA=ANALOGUE,M=mono,T=Preamp\r\n",
    ) {
        Ok(h) => h,
        Err(err) => {
            assert!(false, "CodingHistory 解析失败：{err}");
            CodingHistory::default()
        }
    };
    BextChunk {
        description: "广播母带录制片段".to_string(),
        originator: "UnboundDAW".to_string(),
        originator_reference: "UBD202602280001".to_string(),
        origination_date: date,
        origination_time: time,
        time_reference: TimeReference::from_samples(48_000 * 3661 + 12_000),
        version: BextVersion::V2,
        umid: build_sample_umid(true),
        loudness: LoudnessMetrics {
            loudness_value: Some(-2300),
            loudness_range: Some(620),
            max_true_peak_level: Some(-120),
            max_momentary_loudness_level: Some(-1850),
            max_short_term_loudness_level: Some(-2010),
        },
        coding_history: history,
    }
}

#[test]
fn bext_v2_roundtrip_and_snapshot() {
    let mut chunk = build_valid_v2_chunk();
    chunk.description = "Broadcast Master Take 01".to_string();
    let opts = BextValidationOptions {
        strict_reserved_zero: true,
        require_non_empty_originator: true,
        require_umid_in_v1_plus: true,
    };
    let encoded = match chunk.encode(&opts) {
        Ok(bytes) => bytes,
        Err(err) => {
            assert!(false, "编码失败：{err}");
            return;
        }
    };
    assert!(encoded.len() > 602);
    let decoded = match BextChunk::parse(&encoded, &opts) {
        Ok(parsed) => parsed,
        Err(err) => {
            assert!(false, "解码失败：{err}");
            return;
        }
    };
    assert_eq!(decoded, chunk);

    let snap = decoded.export_snapshot();
    assert_eq!(snap.fields.get("version").map(String::as_str), Some("2"));
    assert_eq!(
        snap.fields.get("loudness_value_lufs").map(String::as_str),
        Some("-23.00")
    );
    assert_eq!(
        snap.fields.get("loudness_range_lu").map(String::as_str),
        Some("6.20")
    );
    assert_eq!(
        snap.fields.get("max_true_peak_dbtp").map(String::as_str),
        Some("-1.20")
    );
    assert_eq!(
        snap.fields.get("umid_extended").map(String::as_str),
        Some("true")
    );
    assert!(snap.coding_history_keys.contains("A"));
    assert!(snap.coding_history_keys.contains("F"));
    let report = snap.to_kv_report();
    assert!(report.contains("originator=UnboundDAW"));
    assert!(report.contains("coding_history_keys="));
}

#[test]
fn bext_version_rules_and_rejections() {
    let opts = BextValidationOptions::default();
    let mut v0 = build_valid_v2_chunk();
    v0.description = "Legacy V0 Take".to_string();
    v0.version = BextVersion::V0;
    v0.loudness = LoudnessMetrics::default();
    assert!(matches!(
        v0.encode(&opts),
        Err(BwfBextError::UmidNotAllowedInV0)
    ));

    v0.umid = SmpteUmid::zero();
    let encoded_v0 = match v0.encode(&opts) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "V0 编码失败：{err}");
            return;
        }
    };
    assert!(BextChunk::parse(&encoded_v0, &opts).is_ok());

    let mut v1 = v0.clone();
    v1.version = BextVersion::V1;
    v1.umid = build_sample_umid(false);
    v1.loudness.loudness_value = Some(-1400);
    assert!(matches!(
        v1.encode(&opts),
        Err(BwfBextError::LoudnessNotAllowedBeforeV2 { version: 1 })
    ));

    let mut bad_ver = encoded_v0.clone();
    bad_ver[346] = 3;
    bad_ver[347] = 0;
    assert!(matches!(
        BextChunk::parse(&bad_ver, &opts),
        Err(BwfBextError::UnsupportedVersion { version: 3 })
    ));

    let mut bad_reserved = encoded_v0;
    bad_reserved[500] = 0x5A;
    assert!(matches!(
        BextChunk::parse(&bad_reserved, &opts),
        Err(BwfBextError::ReservedBytesNonZero {
            first_offset: 500,
            value: 0x5A
        })
    ));
}

#[test]
fn date_time_and_leap_year_validation() {
    assert!(OriginationDate::parse("2024-02-29").is_ok());
    assert!(OriginationDate::parse("2025-02-29").is_err());
    assert!(OriginationDate::parse("2000-02-29").is_ok());
    assert!(OriginationDate::parse("1900-02-29").is_err());
    assert!(OriginationDate::parse("2026-13-01").is_err());
    assert!(OriginationDate::parse("2026/02/01").is_err());

    let t = match OriginationTime::parse("23:59:59") {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "时间解析失败：{err}");
            return;
        }
    };
    assert_eq!(t.seconds_since_midnight(), 86_399);
    assert!(OriginationTime::parse("24:00:00").is_err());
    assert!(OriginationTime::parse("12:60:00").is_err());
    assert!(OriginationTime::parse("12:00:60").is_err());
}

#[test]
fn time_reference_and_spot_to_timecode() {
    let samples = (3u64 << 32) | 0x1234_5678u64;
    let tr = TimeReference::from_samples(samples);
    assert_eq!(tr.low, 0x1234_5678);
    assert_eq!(tr.high, 3);
    assert_eq!(tr.as_samples(), samples);

    let clip_tr = TimeReference::from_samples(48_000 * 3661 + 24_000);
    let placed = match spot_to_timecode(clip_tr, 48_000, 48_000 * 3600, 24, 1, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "落位计算失败：{err}");
            return;
        }
    };
    assert_eq!(placed.target_timeline_samples, 48_000 * 61 + 24_000);
    assert_eq!(placed.target_seconds, 61);
    assert_eq!(placed.target_remainder_samples, 24_000);
    assert_eq!(placed.timecode.format_ndf(), "00:01:01:12");
    assert!(!placed.clipped_before_origin);

    assert!(matches!(
        spot_to_timecode(TimeReference::from_samples(100), 48_000, 1000, 25, 1, false),
        Err(BwfBextError::InvalidSpotTimeline { .. })
    ));

    let clamped =
        match spot_to_timecode(TimeReference::from_samples(100), 48_000, 1000, 25, 1, true) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "钳制落位失败：{err}");
                return;
            }
        };
    assert!(clamped.clipped_before_origin);
    assert_eq!(clamped.target_timeline_samples, 0);
    assert_eq!(clamped.offset_from_origin_samples, -900);
}

#[test]
fn umid_hex_and_coding_history_errors() {
    let umid = build_sample_umid(true);
    let hex = umid.to_hex_upper();
    let parsed = match SmpteUmid::from_hex(&hex) {
        Ok(u) => u,
        Err(err) => {
            assert!(false, "UMID 十六进制解码失败：{err}");
            return;
        }
    };
    assert_eq!(parsed, umid);
    assert_eq!(parsed.basic_hex_upper().len(), 64);

    let mut bad_prefix = [0u8; 64];
    bad_prefix[0] = 0xFF;
    assert!(matches!(
        SmpteUmid::from_bytes(&bad_prefix),
        Err(BwfBextError::InvalidUmidPrefix { .. })
    ));

    assert!(matches!(
        CodingHistory::parse(b"INVALID_TOKEN_NO_EQ\r\n"),
        Err(BwfBextError::InvalidCodingHistoryLine { line_number: 1, .. })
    ));
    assert!(matches!(
        CodingHistory::parse(b"A=PCM,A=FLOAT\r\n"),
        Err(BwfBextError::InvalidCodingHistoryLine { line_number: 1, .. })
    ));
    assert!(matches!(
        CodingHistory::parse(&[0xC3, 0xA9]),
        Err(BwfBextError::NonAsciiField {
            field: "CodingHistory",
            ..
        })
    ));
}

#[test]
fn loudness_range_and_undefined_sentinel() {
    let decoded = match LoudnessMetrics::from_raw_fields(i16::MAX, 450, -100, i16::MAX, -1800) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "响度解析失败：{err}");
            return;
        }
    };
    assert_eq!(decoded.loudness_value, None);
    assert_eq!(decoded.loudness_range, Some(450));
    assert_eq!(decoded.max_true_peak_level, Some(-100));
    assert_eq!(decoded.max_momentary_loudness_level, None);
    assert_eq!(decoded.max_short_term_loudness_level, Some(-1800));

    assert!(matches!(
        LoudnessMetrics::from_raw_fields(-10000, 0, 0, 0, 0),
        Err(BwfBextError::LoudnessOutOfRange {
            field: "LoudnessValue",
            ..
        })
    ));
    assert!(matches!(
        LoudnessMetrics::from_raw_fields(-2300, -1, 0, 0, 0),
        Err(BwfBextError::LoudnessOutOfRange {
            field: "LoudnessRange",
            ..
        })
    ));
}

#[test]
fn chunk_too_short_and_non_ascii_rejected() {
    let opts = BextValidationOptions::default();
    assert!(matches!(
        BextChunk::parse(&[0u8; 100], &opts),
        Err(BwfBextError::ChunkTooShort {
            actual: 100,
            expected_min: 602
        })
    ));

    let mut chunk = build_valid_v2_chunk();
    assert!(matches!(
        chunk.encode(&opts),
        Err(BwfBextError::NonAsciiField {
            field: "Description",
            ..
        })
    ));
    chunk.description = "a".repeat(257);
    assert!(matches!(
        chunk.encode(&opts),
        Err(BwfBextError::FieldTooLong {
            field: "Description",
            actual: 257,
            max: 256
        })
    ));
}
