use super::{
    CsvColumn, CsvDialect, CsvErrorCode, DuplicateIdPolicy, EntryKind, ExportSchema,
    ImportValidationRule, LineEnding, MarkerRegionRecord, OverlapPolicy, TimeFormat,
    compute_records_digest, escape_csv_field, export_records_to_csv, format_time,
    import_records_from_csv, parse_csv_rows, parse_time, validate_color_hex,
};

fn sample_records() -> Vec<MarkerRegionRecord> {
    let mut m1 = MarkerRegionRecord::marker("M-01", "前奏起点", 0);
    m1.color_hex = "#33A1FD".to_string();
    m1.category = "结构".to_string();
    m1.notes = "含逗号,引号\"与换行\n测试".to_string();

    let mut r1 = MarkerRegionRecord::region("R-01", "主歌 A", 48_000, 192_000);
    r1.color_hex = "#10B981".to_string();
    r1.category = "段落".to_string();
    r1.notes = "第一段人声进入".to_string();

    let mut m2 = MarkerRegionRecord::marker("M-02", "鼓组重音", 96_000);
    m2.color_hex = "#F59E0B80".to_string();
    m2.category = "节奏".to_string();

    vec![r1, m2, m1]
}

#[test]
fn round_trip_samples_rfc4180() {
    let records = sample_records();
    let schema = ExportSchema::default();
    let dialect = CsvDialect::standard_rfc4180();
    let rule = ImportValidationRule::default();

    let exported = export_records_to_csv(&records, &schema, &dialect);
    assert!(exported.is_ok());
    let exported = match exported {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(exported.row_count, 3);
    assert_eq!(exported.marker_count, 2);
    assert_eq!(exported.region_count, 1);

    let imported = import_records_from_csv(&exported.csv_text, &dialect, &rule);
    assert!(imported.is_ok());
    let imported = match imported {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(imported.marker_count, 2);
    assert_eq!(imported.region_count, 1);
    assert_eq!(imported.skipped_duplicates, 0);
    assert_eq!(imported.digest_fnv1a64, exported.digest_fnv1a64);
    assert_eq!(imported.records[0].id, "M-01");
    assert_eq!(imported.records[0].notes, "含逗号,引号\"与换行\n测试");
    assert_eq!(imported.records[1].id, "R-01");
    assert_eq!(imported.records[2].id, "M-02");
}

#[test]
fn round_trip_excel_zh_bom_crlf_timecode() {
    let dialect = CsvDialect::excel_zh_friendly();
    let schema = ExportSchema::default();
    let rule = ImportValidationRule::default();
    let r = MarkerRegionRecord::region("R-10", "副歌", 48_000, 144_000);

    let exported = match export_records_to_csv(&[r], &schema, &dialect) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(exported.csv_text.starts_with('\u{feff}'));
    assert!(exported.csv_text.contains("\r\n"));

    let imported = match import_records_from_csv(&exported.csv_text, &dialect, &rule) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(imported.records.len(), 1);
    assert_eq!(imported.records[0].start_samples, 48_000);
    assert_eq!(imported.records[0].end_samples, Some(144_000));
}

#[test]
fn escape_and_parse_csv_special_chars() {
    let escaped = escape_csv_field("a,b\"c\nd", ',', '"');
    assert_eq!(escaped, "\"a,b\"\"c\nd\"");

    let mut dialect = CsvDialect::standard_rfc4180();
    dialect.line_ending = LineEnding::CrLf;
    let rows = match parse_csv_rows("a,b\r\n\"x,y\",\"1\"\"2\n3\"\r\n", &dialect) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1][0], "x,y");
    assert_eq!(rows[1][1], "1\"2\n3");
}

#[test]
fn unclosed_quote_returns_chinese_error() {
    let dialect = CsvDialect::standard_rfc4180();
    let err = parse_csv_rows("id,kind,start\n\"M1,marker,0", &dialect);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code, CsvErrorCode::UnclosedQuote);
        assert!(e.message_zh().contains("未闭合"));
    }
}

#[test]
fn time_format_conversions() {
    let mut dialect = CsvDialect::standard_rfc4180();
    dialect.sample_rate = 48_000;
    dialect.frame_rate = 24;
    dialect.bpm = 120.0;

    dialect.time_format = TimeFormat::Seconds;
    let s = format_time(72_000, &dialect);
    assert_eq!(s, "1.500000");
    assert_eq!(
        parse_time(&s, TimeFormat::Seconds, &dialect, None, "start").ok(),
        Some(72_000)
    );

    dialect.time_format = TimeFormat::Milliseconds;
    let ms = format_time(24_000, &dialect);
    assert_eq!(ms, "500.000");
    assert_eq!(
        parse_time(&ms, TimeFormat::Milliseconds, &dialect, None, "start").ok(),
        Some(24_000)
    );

    dialect.time_format = TimeFormat::Timecode;
    let tc = format_time(48_000 * 65 + 2_000, &dialect);
    assert_eq!(tc, "00:01:05:01");
    assert_eq!(
        parse_time(&tc, TimeFormat::Timecode, &dialect, None, "start").ok(),
        Some(48_000 * 65 + 2_000)
    );

    dialect.time_format = TimeFormat::Beats;
    let bt = format_time(96_000, &dialect);
    assert_eq!(bt, "4.0000");
    assert_eq!(
        parse_time(&bt, TimeFormat::Beats, &dialect, None, "start").ok(),
        Some(96_000)
    );
}

#[test]
fn duplicate_id_policies() {
    let csv = "id,kind,start,name\nM1,marker,0,first\nM1,marker,100,second\n";
    let dialect = CsvDialect::standard_rfc4180();

    let reject = ImportValidationRule {
        duplicate_id_policy: DuplicateIdPolicy::Reject,
        ..ImportValidationRule::default()
    };
    let err = import_records_from_csv(csv, &dialect, &reject);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code, CsvErrorCode::DuplicateId);
        assert!(e.message_zh().contains("重复编号"));
    }

    let keep_first = ImportValidationRule {
        duplicate_id_policy: DuplicateIdPolicy::KeepFirst,
        ..ImportValidationRule::default()
    };
    if let Ok(rep) = import_records_from_csv(csv, &dialect, &keep_first) {
        assert_eq!(rep.records.len(), 1);
        assert_eq!(rep.records[0].name, "first");
        assert_eq!(rep.skipped_duplicates, 1);
    } else {
        assert_eq!(1, 2);
    }

    let keep_last = ImportValidationRule {
        duplicate_id_policy: DuplicateIdPolicy::KeepLast,
        ..ImportValidationRule::default()
    };
    if let Ok(rep) = import_records_from_csv(csv, &dialect, &keep_last) {
        assert_eq!(rep.records.len(), 1);
        assert_eq!(rep.records[0].name, "second");
        assert_eq!(rep.skipped_duplicates, 1);
    } else {
        assert_eq!(1, 2);
    }
}

#[test]
fn overlapping_region_policy_rejects_overlap() {
    let csv = "id,kind,start,end\nR1,region,0,1000\nR2,region,500,1500\n";
    let dialect = CsvDialect::standard_rfc4180();
    let rule = ImportValidationRule {
        overlap_policy: OverlapPolicy::Reject,
        ..ImportValidationRule::default()
    };
    let err = import_records_from_csv(csv, &dialect, &rule);
    assert!(err.is_err());
    if let Err(e) = err {
        assert_eq!(e.code, CsvErrorCode::OverlappingRegion);
        assert!(e.message_zh().contains("重叠"));
    }
}

#[test]
fn sample_rate_mismatch_and_invalid_color() {
    let dialect = CsvDialect::standard_rfc4180();
    let rule = ImportValidationRule::default();

    let sr_csv = "id,kind,start,sample_rate\nM1,marker,0,44100\n";
    if let Err(e) = import_records_from_csv(sr_csv, &dialect, &rule) {
        assert_eq!(e.code, CsvErrorCode::InvalidSampleRate);
        assert!(e.message_zh().contains("采样率不匹配"));
    } else {
        assert_eq!(1, 2);
    }

    let color_csv = "id,kind,start,color\nM1,marker,0,red\n";
    if let Err(e) = import_records_from_csv(color_csv, &dialect, &rule) {
        assert_eq!(e.code, CsvErrorCode::InvalidColor);
        assert!(e.message_zh().contains("颜色值格式无效"));
    } else {
        assert_eq!(1, 2);
    }

    assert!(validate_color_hex(""));
    assert!(validate_color_hex("#AABBCC"));
    assert!(validate_color_hex("#aabbccdd"));
    assert!(!validate_color_hex("#12345"));
}

#[test]
fn deterministic_digest_independent_of_input_order() {
    let a = MarkerRegionRecord::marker("M1", "A", 10);
    let b = MarkerRegionRecord::region("R1", "B", 20, 50);
    let d1 = compute_records_digest(&[a.clone(), b.clone()]);
    let d2 = compute_records_digest(&[b, a]);
    assert_eq!(d1, d2);
}

#[test]
fn schema_validation_and_chinese_headers() {
    let bad_schema = ExportSchema {
        columns: vec![
            CsvColumn::Id,
            CsvColumn::Id,
            CsvColumn::Kind,
            CsvColumn::Start,
        ],
    };
    assert!(bad_schema.validate().is_err());

    let missing_schema = ExportSchema {
        columns: vec![CsvColumn::Id, CsvColumn::Name],
    };
    assert!(missing_schema.validate().is_err());

    let zh_csv = "编号,类型,开始,结束,名称\nR1,区间,100,400,桥段\n";
    let dialect = CsvDialect::standard_rfc4180();
    let rule = ImportValidationRule::default();
    if let Ok(rep) = import_records_from_csv(zh_csv, &dialect, &rule) {
        assert_eq!(rep.records.len(), 1);
        assert_eq!(rep.records[0].kind, EntryKind::Region);
        assert_eq!(rep.records[0].duration_samples(), 300);
    } else {
        assert_eq!(1, 2);
    }
}
