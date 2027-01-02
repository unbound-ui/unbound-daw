use super::{
    ConflictKeyMode, ConflictResolutionStrategy, ExportConfig, ExportDelimiter, LineEnding,
    QuotingPolicy, SubframePrecision, SubframeRoundingMode, TimecodeFrameRate, TimelineEntry,
    TimelineExportError, TimelineItemKind, build_conflict_key, deduplicate_entries,
    export_timeline_csv_tsv, format_delimited_field, samples_to_subframe_timecode,
    sanitize_and_truncate_field, ticks_to_samples, validate_color_hex, validate_config,
    validate_entry,
};

fn sample_marker(id: &str, name: &str, start_tick: u64) -> TimelineEntry {
    TimelineEntry {
        id: id.to_string(),
        kind: TimelineItemKind::Marker,
        name: name.to_string(),
        start_tick,
        end_tick: None,
        color_hex: "#33AAFF".to_string(),
        notes: String::new(),
        category: "段落".to_string(),
        revision: 1,
        locked: false,
    }
}

fn sample_region(id: &str, name: &str, start_tick: u64, end_tick: u64) -> TimelineEntry {
    TimelineEntry {
        id: id.to_string(),
        kind: TimelineItemKind::Region,
        name: name.to_string(),
        start_tick,
        end_tick: Some(end_tick),
        color_hex: "#FF8800".to_string(),
        notes: String::new(),
        category: "编排".to_string(),
        revision: 1,
        locked: false,
    }
}

#[test]
fn validates_config_boundaries() {
    let mut cfg = ExportConfig::default();
    assert!(validate_config(&cfg).is_ok());

    cfg.sample_rate_hz = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(TimelineExportError::InvalidSampleRate { value: 0 })
    );

    cfg = ExportConfig::default();
    cfg.ppq_ticks_per_beat = 0;
    assert_eq!(
        validate_config(&cfg),
        Err(TimelineExportError::InvalidPpq { value: 0 })
    );

    cfg = ExportConfig::default();
    cfg.tempo_milli_bpm = 500;
    assert_eq!(
        validate_config(&cfg),
        Err(TimelineExportError::InvalidTempoMilliBpm { value: 500 })
    );

    cfg = ExportConfig::default();
    cfg.start_hour_offset = 24;
    assert_eq!(
        validate_config(&cfg),
        Err(TimelineExportError::InvalidStartHourOffset { value: 24 })
    );
}

#[test]
fn validates_entry_rules_and_colors() {
    assert!(validate_color_hex(""));
    assert!(validate_color_hex("#a1B2c3"));
    assert!(!validate_color_hex("a1B2c3"));
    assert!(!validate_color_hex("#12345"));
    assert!(!validate_color_hex("#12345G"));

    let mut bad_id = sample_marker("  ", "前奏", 0);
    assert_eq!(
        validate_entry(&bad_id, 2),
        Err(TimelineExportError::EmptyIdentifier { index: 2 })
    );

    bad_id.id = "m1".to_string();
    bad_id.name = "".to_string();
    assert_eq!(
        validate_entry(&bad_id, 0),
        Err(TimelineExportError::EmptyName {
            id: "m1".to_string()
        })
    );

    let mut bad_marker = sample_marker("m2", "副歌", 100);
    bad_marker.end_tick = Some(200);
    assert_eq!(
        validate_entry(&bad_marker, 0),
        Err(TimelineExportError::MarkerHasNonZeroDuration {
            id: "m2".to_string(),
            start_tick: 100,
            end_tick: 200,
        })
    );

    let mut bad_region = sample_region("r1", "主歌", 500, 500);
    assert_eq!(
        validate_entry(&bad_region, 0),
        Err(TimelineExportError::InvalidRegionRange {
            id: "r1".to_string(),
            start_tick: 500,
            end_tick: 500,
        })
    );

    bad_region.end_tick = None;
    assert_eq!(
        validate_entry(&bad_region, 0),
        Err(TimelineExportError::MissingRegionEndTick {
            id: "r1".to_string()
        })
    );
}

#[test]
fn converts_ticks_to_samples_with_rounding_modes() {
    let s_trunc = ticks_to_samples(1, 960, 120_000, 48_000, SubframeRoundingMode::Truncate);
    assert_eq!(s_trunc, Ok(25));

    let s_exact = ticks_to_samples(
        960,
        960,
        120_000,
        48_000,
        SubframeRoundingMode::NearestHalfUp,
    );
    assert_eq!(s_exact, Ok(24_000));

    let trunc = ticks_to_samples(1, 960, 120_000, 44_100, SubframeRoundingMode::Truncate);
    let half = ticks_to_samples(1, 960, 120_000, 44_100, SubframeRoundingMode::NearestHalfUp);
    let ceil = ticks_to_samples(1, 960, 120_000, 44_100, SubframeRoundingMode::Ceil);
    assert_eq!(trunc, Ok(22));
    assert_eq!(half, Ok(23));
    assert_eq!(ceil, Ok(23));
}

#[test]
fn formats_subframe_timecode_non_drop_and_drop_frame() {
    let cfg = ExportConfig {
        frame_rate: TimecodeFrameRate::Fps30,
        subframe_precision: SubframePrecision::HundredthsSubframes,
        sample_rate_hz: 48_000,
        start_hour_offset: 1,
        ..ExportConfig::default()
    };
    let tc = samples_to_subframe_timecode(48_000 * 65 + 800, &cfg);
    assert!(tc.is_ok());
    if let Ok(val) = tc {
        assert_eq!(
            val.format_with_precision(cfg.subframe_precision),
            "01:01:05:00.50"
        );
        assert_eq!(
            val.format_with_precision(SubframePrecision::IntegerFrames),
            "01:01:05:00"
        );
    }

    let quarter_cfg = ExportConfig {
        frame_rate: TimecodeFrameRate::Fps25,
        subframe_precision: SubframePrecision::QuarterSubframes,
        sample_rate_hz: 48_000,
        ..ExportConfig::default()
    };
    let qtc = samples_to_subframe_timecode(480, &quarter_cfg);
    assert!(qtc.is_ok());
    if let Ok(val) = qtc {
        assert_eq!(
            val.format_with_precision(SubframePrecision::QuarterSubframes),
            "00:00:00:00.1"
        );
    }

    let df_cfg = ExportConfig {
        frame_rate: TimecodeFrameRate::Fps2997Drop,
        subframe_precision: SubframePrecision::IntegerFrames,
        sample_rate_hz: 48_000,
        ..ExportConfig::default()
    };
    let samples_1min = (1800u64 * 48_000 * 1_001) / 30_000;
    let df_tc = samples_to_subframe_timecode(samples_1min, &df_cfg);
    assert!(df_tc.is_ok());
    if let Ok(val) = df_tc {
        assert!(val.is_drop_frame);
        assert_eq!(
            val.format_with_precision(SubframePrecision::IntegerFrames),
            "00:01:00;02"
        );
    }
}

#[test]
fn deduplicates_with_all_conflict_strategies() {
    let mut e1 = sample_marker("m1", "副歌", 960);
    e1.notes = "主唱进入".to_string();
    e1.color_hex = "".to_string();
    e1.revision = 1;

    let mut e2 = sample_marker("m2", "副歌", 960);
    e2.notes = "鼓组切换".to_string();
    e2.color_hex = "#00FF00".to_string();
    e2.revision = 3;

    let entries = vec![e1.clone(), e2.clone()];

    let mut cfg = ExportConfig {
        conflict_strategy: ConflictResolutionStrategy::KeepFirst,
        ..ExportConfig::default()
    };
    let res_first = deduplicate_entries(&entries, &cfg);
    assert!(res_first.is_ok());
    if let Ok((items, conflicts, summary)) = res_first {
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "m1");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(summary.skipped_conflicts, 1);
    }

    cfg.conflict_strategy = ConflictResolutionStrategy::KeepLatest;
    let res_latest = deduplicate_entries(&entries, &cfg);
    assert!(res_latest.is_ok());
    if let Ok((items, _, _)) = res_latest {
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "m2");
    }

    cfg.conflict_strategy = ConflictResolutionStrategy::MergeNotesAndKeepFirst;
    let res_merge = deduplicate_entries(&entries, &cfg);
    assert!(res_merge.is_ok());
    if let Ok((items, _, summary)) = res_merge {
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "m1");
        assert_eq!(items[0].notes, "主唱进入 | 鼓组切换");
        assert_eq!(items[0].color_hex, "#00FF00");
        assert_eq!(items[0].revision, 3);
        assert_eq!(summary.merged_conflicts, 1);
    }

    cfg.conflict_strategy = ConflictResolutionStrategy::SuffixIndex;
    let res_suffix = deduplicate_entries(&entries, &cfg);
    assert!(res_suffix.is_ok());
    if let Ok((items, _, summary)) = res_suffix {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "副歌");
        assert_eq!(items[1].name, "副歌 (2)");
        assert_eq!(summary.renamed_conflicts, 1);
    }

    cfg.conflict_strategy = ConflictResolutionStrategy::Reject;
    let res_reject = deduplicate_entries(&entries, &cfg);
    assert_eq!(
        res_reject,
        Err(TimelineExportError::DuplicateConflictRejected {
            key: build_conflict_key(&e1, ConflictKeyMode::KindAndStartTick),
            existing_id: "m1".to_string(),
            incoming_id: "m2".to_string(),
        })
    );
}

#[test]
fn sanitizes_formula_injection_and_formats_csv_tsv() {
    let (neut, was_neut, was_trunc) =
        sanitize_and_truncate_field("=SUM(A1:A2)", 0, ExportDelimiter::Csv, true);
    assert_eq!(neut, "'=SUM(A1:A2)");
    assert!(was_neut);
    assert!(!was_trunc);

    let (tsv_clean, _, tsv_trunc) =
        sanitize_and_truncate_field("甲\t乙\n丙丁", 4, ExportDelimiter::Tsv, true);
    assert_eq!(tsv_clean, "甲 乙 ");
    assert!(tsv_trunc);

    assert_eq!(
        format_delimited_field(
            "a, \"b\"",
            ExportDelimiter::Csv,
            QuotingPolicy::Minimal,
            true
        ),
        "\"a, \"\"b\"\"\""
    );
    assert_eq!(
        format_delimited_field(
            "123",
            ExportDelimiter::Csv,
            QuotingPolicy::AlwaysQuote,
            false
        ),
        "\"123\""
    );
    assert_eq!(
        format_delimited_field(
            "标记",
            ExportDelimiter::Tsv,
            QuotingPolicy::QuoteTextFields,
            true
        ),
        "\"标记\""
    );
}

#[test]
fn exports_full_csv_and_tsv_with_bom_and_crlf() {
    let mut m = sample_marker("m1", "=开头", 1920);
    m.notes = "含,逗号与\"引号\"".to_string();
    m.locked = true;
    let r = sample_region("r1", "主歌A", 0, 960);

    let csv_cfg = ExportConfig {
        delimiter: ExportDelimiter::Csv,
        line_ending: LineEnding::CrLf,
        include_utf8_bom: true,
        include_header: true,
        neutralize_formula_injection: true,
        sort_output: true,
        ..ExportConfig::default()
    };

    let res = export_timeline_csv_tsv(&[m, r], &csv_cfg);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert!(out.content.starts_with('\u{feff}'));
        assert!(out.content.ends_with("\r\n"));
        assert_eq!(out.rows.len(), 3);
        assert_eq!(out.rows[1][0], "区间");
        assert_eq!(out.rows[2][0], "标记点");
        assert_eq!(out.rows[2][2], "'=开头");
        assert_eq!(out.rows[2][13], "是");
        assert_eq!(out.summary.exported_markers, 1);
        assert_eq!(out.summary.exported_regions, 1);
        assert_eq!(out.summary.formula_neutralized_fields, 1);
    }

    let tsv_cfg = ExportConfig {
        delimiter: ExportDelimiter::Tsv,
        line_ending: LineEnding::Lf,
        include_utf8_bom: false,
        include_header: false,
        ..ExportConfig::default()
    };
    let tsv_res = export_timeline_csv_tsv(&[sample_marker("m3", "尾奏", 3840)], &tsv_cfg);
    assert!(tsv_res.is_ok());
    if let Ok(out) = tsv_res {
        assert_eq!(out.rows.len(), 1);
        assert!(out.content.contains('\t'));
        assert!(out.content.ends_with('\n'));
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = TimelineExportError::TooManyRecords {
        count: 11,
        limit: 10,
    };
    let msg = err.to_string();
    assert!(msg.contains("导出条目数量超限"));
    assert!(msg.contains("11"));
    assert!(msg.contains("10"));
}
