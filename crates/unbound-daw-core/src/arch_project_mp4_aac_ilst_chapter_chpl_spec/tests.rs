use super::{
    ChapterAtomError, ChapterPolicy, ChapterRoundingMode, RawChapterInput, build_tref_stts_deltas,
    chpl_ticks_to_ms, chpl_ticks_to_samples, chpl_ticks_to_track_ticks, chpl_timescale,
    convert_ticks_u64, decode_chpl_box, decode_tref_chap_box, encode_chpl_box,
    encode_tref_chap_box, evaluate_chapter_export_plan, export_chapter_tsv_report,
    export_cue_sheet_chapters, export_podcast_ffmetadata, export_podcast_json,
    format_podcast_timestamp, format_timestamp_hhmmss_ms, max_chpl_entries, max_chpl_title_bytes,
    max_tref_text_bytes, ms_timescale, ms_to_chpl_ticks, normalize_chapter_title,
    parse_timestamp_to_ms, samples_to_chpl_ticks, track_ticks_to_chpl_ticks,
    validate_and_canonicalize_chapters,
};

fn make_raw(ms: u64, title: &str) -> RawChapterInput {
    RawChapterInput {
        start_chpl_ticks: ms * 10_000,
        title: String::from(title),
        url: None,
        img_url: None,
    }
}

#[test]
fn timescale_constants_match_mp4_spec() {
    assert_eq!(chpl_timescale(), 10_000_000);
    assert_eq!(ms_timescale(), 1_000);
    assert_eq!(max_chpl_entries(), 255);
    assert_eq!(max_chpl_title_bytes(), 255);
    assert_eq!(max_tref_text_bytes(), 65_535);
}

#[test]
fn convert_ticks_rounding_modes_work() {
    let ticks_half_ms = 5_000_u64;
    assert_eq!(
        chpl_ticks_to_ms(ticks_half_ms, ChapterRoundingMode::Floor),
        Ok(0)
    );
    assert_eq!(
        chpl_ticks_to_ms(ticks_half_ms, ChapterRoundingMode::RoundHalfUp),
        Ok(1)
    );
    assert_eq!(
        chpl_ticks_to_ms(ticks_half_ms, ChapterRoundingMode::Ceil),
        Ok(1)
    );

    let ticks_below_half = 4_999_u64;
    assert_eq!(
        chpl_ticks_to_ms(ticks_below_half, ChapterRoundingMode::RoundHalfUp),
        Ok(0)
    );
    assert_eq!(
        chpl_ticks_to_ms(ticks_below_half, ChapterRoundingMode::Ceil),
        Ok(1)
    );

    assert_eq!(ms_to_chpl_ticks(1_234), Ok(12_340_000));
    assert_eq!(
        chpl_ticks_to_track_ticks(10_000_000, 48_000, ChapterRoundingMode::RoundHalfUp),
        Ok(48_000)
    );
    assert_eq!(
        track_ticks_to_chpl_ticks(48_000, 48_000, ChapterRoundingMode::RoundHalfUp),
        Ok(10_000_000)
    );
    assert_eq!(
        samples_to_chpl_ticks(44_100, 44_100, ChapterRoundingMode::RoundHalfUp),
        Ok(10_000_000)
    );
    assert_eq!(
        chpl_ticks_to_samples(5_000_000, 44_100, ChapterRoundingMode::RoundHalfUp),
        Ok(22_050)
    );
}

#[test]
fn convert_ticks_rejects_zero_scale_and_overflow() {
    assert!(matches!(
        convert_ticks_u64(10, 0, 1000, ChapterRoundingMode::Floor),
        Err(ChapterAtomError::ZeroTimescale { .. })
    ));
    assert!(matches!(
        convert_ticks_u64(10, 1000, 0, ChapterRoundingMode::Floor),
        Err(ChapterAtomError::ZeroTimescale { .. })
    ));
    assert!(matches!(
        convert_ticks_u64(u64::MAX, 1, 2, ChapterRoundingMode::Floor),
        Err(ChapterAtomError::NumericOverflow { .. })
    ));
}

#[test]
fn timestamp_formatting_and_parsing_roundtrip() {
    assert_eq!(format_timestamp_hhmmss_ms(3_723_456), "01:02:03.456");
    assert_eq!(format_podcast_timestamp(3_723_000), "01:02:03");
    assert_eq!(format_podcast_timestamp(125_000), "02:05");

    assert_eq!(parse_timestamp_to_ms("01:02:03.456"), Ok(3_723_456));
    assert_eq!(parse_timestamp_to_ms("02:05.5"), Ok(125_500));
    assert_eq!(parse_timestamp_to_ms("02:05.05"), Ok(125_050));
    assert_eq!(parse_timestamp_to_ms("00:30"), Ok(30_000));

    assert!(matches!(
        parse_timestamp_to_ms(""),
        Err(ChapterAtomError::InvalidTimestampFormat { .. })
    ));
    assert!(matches!(
        parse_timestamp_to_ms("01:60:00"),
        Err(ChapterAtomError::InvalidTimestampFormat { .. })
    ));
    assert!(matches!(
        parse_timestamp_to_ms("00:12.1234"),
        Err(ChapterAtomError::InvalidTimestampFormat { .. })
    ));
}

#[test]
fn title_normalization_cleans_controls_whitespace_and_utf8_bounds() {
    let norm =
        normalize_chapter_title(0, "\u{FEFF}  第一\u{200B}章\t\n开场\u{3000}白  ", 255, true);
    let ok = match norm {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(ok.text, "第一章 开场 白");
    assert!(ok.sanitized_controls);
    assert!(ok.collapsed_whitespace);
    assert!(!ok.truncated);

    let truncated = normalize_chapter_title(1, "你好世界测试标题", 10, true);
    let ok_trunc = match truncated {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(ok_trunc.text, "你好世");
    assert_eq!(ok_trunc.normalized_bytes, 9);
    assert!(ok_trunc.truncated);

    assert!(matches!(
        normalize_chapter_title(2, "你好世界", 6, false),
        Err(ChapterAtomError::TitleTooLong { .. })
    ));
    assert!(matches!(
        normalize_chapter_title(3, "\u{200B}\t \n", 255, true),
        Err(ChapterAtomError::EmptyTitle { .. })
    ));
}

#[test]
fn validate_and_canonicalize_enforces_monotonic_and_duration() {
    let raw = vec![make_raw(5_000, "主体"), make_raw(15_000, "结语")];
    let policy = ChapterPolicy {
        auto_insert_intro_at_zero: true,
        min_chapter_duration_ms: 1_000,
        ..ChapterPolicy::default()
    };
    let canonical = match validate_and_canonicalize_chapters(&raw, Some(300_000_000), &policy) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(canonical.len(), 3);
    assert_eq!(canonical[0].start_ms, 0);
    assert_eq!(canonical[0].title.text, "开场");
    assert_eq!(canonical[1].end_chpl_ticks, Some(150_000_000));
    assert_eq!(canonical[2].end_chpl_ticks, Some(300_000_000));

    let dup = vec![make_raw(0, "甲"), make_raw(0, "乙")];
    assert!(matches!(
        validate_and_canonicalize_chapters(&dup, None, &ChapterPolicy::default()),
        Err(ChapterAtomError::DuplicateTimestamp { .. })
    ));

    let backward = vec![make_raw(5_000, "甲"), make_raw(1_000, "乙")];
    assert!(matches!(
        validate_and_canonicalize_chapters(&backward, None, &ChapterPolicy::default()),
        Err(ChapterAtomError::NonMonotonicTimestamp { .. })
    ));

    let over = vec![make_raw(5_000, "甲")];
    assert!(matches!(
        validate_and_canonicalize_chapters(&over, Some(10_000), &ChapterPolicy::default()),
        Err(ChapterAtomError::TimestampExceedsDuration { .. })
    ));
}

#[test]
fn chpl_and_tref_box_roundtrip_and_error_cases() {
    let raw = vec![
        make_raw(0, "开场介绍"),
        make_raw(60_000, "技术深潜 #1"),
        make_raw(125_500, "问答与总结"),
    ];
    let policy = ChapterPolicy::default();
    let canonical = match validate_and_canonicalize_chapters(&raw, Some(1_800_000_000), &policy) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };

    let chpl_bytes = match encode_chpl_box(&canonical) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let decoded = match decode_chpl_box(&chpl_bytes) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(decoded.len(), 3);
    assert_eq!(decoded[0].title, "开场介绍");
    assert_eq!(decoded[1].start_chpl_ticks, 600_000_000);
    assert_eq!(decoded[2].title, "问答与总结");

    let mut bad_version = chpl_bytes.clone();
    bad_version[8] = 9;
    assert!(matches!(
        decode_chpl_box(&bad_version),
        Err(ChapterAtomError::UnsupportedBoxVersion { version: 9 })
    ));

    let tref_bytes = match encode_tref_chap_box(4) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(decode_tref_chap_box(&tref_bytes), Ok(4));
    assert!(matches!(
        encode_tref_chap_box(0),
        Err(ChapterAtomError::InvalidTrackId { track_id: 0 })
    ));
}

#[test]
fn stts_deltas_conserve_total_duration_and_exports_work() {
    let raw = vec![
        RawChapterInput {
            start_chpl_ticks: 0,
            title: String::from("开场 = 测试; #1"),
            url: Some(String::from("https:example.com")),
            img_url: None,
        },
        make_raw(33_333, "中段 \"访谈\""),
        make_raw(66_667, "尾声"),
    ];
    let total_ticks = 1_000_000_000_u64;
    let policy = ChapterPolicy::default();
    let canonical = match validate_and_canonicalize_chapters(&raw, Some(total_ticks), &policy) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };

    let deltas = match build_tref_stts_deltas(
        &canonical,
        total_ticks,
        48_000,
        ChapterRoundingMode::RoundHalfUp,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    let total_samples: u64 = deltas.iter().map(|d| u64::from(*d)).sum();
    assert_eq!(total_samples, 4_800_000);

    let ffmeta = match export_podcast_ffmetadata(&canonical, total_ticks) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(ffmeta.starts_with(";FFMETADATA1\n"));
    assert!(ffmeta.contains("title=开场 \\= 测试\\; \\#1"));

    let json = match export_podcast_json(&canonical) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(json.contains("\"version\":\"1.2.0\""));
    assert!(json.contains("\"title\":\"中段 \\\"访谈\\\"\""));

    let cue = match export_cue_sheet_chapters(&canonical, "episode.wav") {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(cue.contains("FILE \"episode.wav\" WAVE"));
    assert!(cue.contains("TRACK 02 AUDIO"));

    let tsv = match export_chapter_tsv_report(&canonical, 1_000, ChapterRoundingMode::RoundHalfUp) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(tsv.contains("0\t00:00:00.000\t0\t0\t"));

    let summary = match evaluate_chapter_export_plan(&raw, total_ticks, 48_000, 2, &policy) {
        Ok(v) => v,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(summary.chapter_count, 3);
    assert_eq!(summary.tref_box_bytes, 20);
    assert_eq!(summary.diagnostics.get("chapters_with_url"), Some(&1));
}
