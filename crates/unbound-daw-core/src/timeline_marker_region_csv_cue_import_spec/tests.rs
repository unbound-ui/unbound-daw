use super::*;

#[test]
fn timecode_milliseconds_round_trip() {
    let samples = [0u64, 5, 420, 59_999, 60_000, 3_661_234, 36_000_001];
    for ms in samples {
        let formatted = match Timecode::format_ms(ms, TimecodeFormat::Milliseconds) {
            Ok(val) => val,
            Err(err) => return assert!(false, "格式化失败：{err}"),
        };
        let parsed = match Timecode::parse_to_ms(&formatted, TimecodeFormat::Milliseconds) {
            Ok(val) => val,
            Err(err) => return assert!(false, "解析失败：{err}"),
        };
        assert_eq!(parsed, ms);
    }
}

#[test]
fn timecode_cue_frames_precision_and_bounds() {
    let ms = 125_500u64;
    let formatted = match Timecode::format_ms(ms, TimecodeFormat::CueFrames) {
        Ok(val) => val,
        Err(err) => return assert!(false, "CUE 格式化失败：{err}"),
    };
    assert_eq!(formatted, "02:05:38");
    let parsed = match Timecode::parse_to_ms(&formatted, TimecodeFormat::CueFrames) {
        Ok(val) => val,
        Err(err) => return assert!(false, "CUE 解析失败：{err}"),
    };
    assert!(parsed.abs_diff(ms) <= 7);

    assert!(Timecode::parse_to_ms("01:60:00", TimecodeFormat::CueFrames).is_err());
    assert!(Timecode::parse_to_ms("01:10:75", TimecodeFormat::CueFrames).is_err());
}

#[test]
fn timecode_smpte_and_samples() {
    let fmt = TimecodeFormat::Smpte {
        fps: 25,
        drop_frame: false,
    };
    let text = match Timecode::format_ms(3_602_400, fmt) {
        Ok(val) => val,
        Err(err) => return assert!(false, "SMPTE 格式化失败：{err}"),
    };
    assert_eq!(text, "01:00:02:10");
    let restored = match Timecode::parse_to_ms(&text, fmt) {
        Ok(val) => val,
        Err(err) => return assert!(false, "SMPTE 解析失败：{err}"),
    };
    assert_eq!(restored, 3_602_400);

    let sample_fmt = TimecodeFormat::Samples {
        sample_rate: 48_000,
    };
    let sample_text = match Timecode::format_ms(1_500, sample_fmt) {
        Ok(val) => val,
        Err(err) => return assert!(false, "采样点格式化失败：{err}"),
    };
    assert_eq!(sample_text, "72000");
    let back_ms = match Timecode::parse_to_ms(&sample_text, sample_fmt) {
        Ok(val) => val,
        Err(err) => return assert!(false, "采样点解析失败：{err}"),
    };
    assert_eq!(back_ms, 1_500);

    assert!(Timecode::format_ms(100, TimecodeFormat::Samples { sample_rate: 0 }).is_err());
}

#[test]
fn entry_validation_and_overlap() {
    assert!(TimelineEntry::marker(1, "   ", 100).is_err());
    assert!(TimelineEntry::region(2, "Bad", 500, 500).is_err());
    assert!(TimelineEntry::region(3, "Bad", 600, 400).is_err());
    assert!(normalize_color_hex("#ff00aa").is_ok());
    assert!(normalize_color_hex("ZZZZZZ").is_err());

    let m = match TimelineEntry::marker(1, "Beat", 1500) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let r1 = match TimelineEntry::region(2, "Verse", 1000, 3000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let r2 = match TimelineEntry::region(3, "Chorus", 2500, 5000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(m.overlaps(&r1));
    assert!(!m.overlaps(&r2));
    assert!(r1.overlaps(&r2));
}

#[test]
fn deduplicate_rename_keep_merge_and_reject() {
    let e1 = match TimelineEntry::marker(1, "Chorus", 10_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let mut e2 = match TimelineEntry::marker(2, "chorus", 20_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    e2.notes = "第二段".to_string();
    let e3 = match TimelineEntry::marker(3, "Chorus", 30_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let items = [e1, e2, e3];

    let rename_cfg = DeduplicateConfig {
        policy: DeduplicatePolicy::RenameWithSuffix,
        scope: DeduplicateScope::ByName,
        case_sensitive: false,
        tolerance_ms: 0,
    };
    let rename_rep = match deduplicate_entries(&items, &rename_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(rename_rep.entries.len(), 3);
    assert_eq!(rename_rep.renamed_count, 2);
    assert_eq!(rename_rep.entries[0].name, "Chorus");
    assert_eq!(rename_rep.entries[1].name, "chorus (2)");
    assert_eq!(rename_rep.entries[2].name, "Chorus (3)");

    let keep_first_cfg = DeduplicateConfig {
        policy: DeduplicatePolicy::KeepFirst,
        ..rename_cfg.clone()
    };
    let first_rep = match deduplicate_entries(&items, &keep_first_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(first_rep.entries.len(), 1);
    assert_eq!(first_rep.removed_count, 2);
    assert_eq!(first_rep.entries[0].start_ms, 10_000);

    let keep_last_cfg = DeduplicateConfig {
        policy: DeduplicatePolicy::KeepLast,
        ..rename_cfg.clone()
    };
    let last_rep = match deduplicate_entries(&items, &keep_last_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(last_rep.entries.len(), 1);
    assert_eq!(last_rep.entries[0].start_ms, 30_000);

    let reject_cfg = DeduplicateConfig {
        policy: DeduplicatePolicy::RejectDuplicates,
        ..rename_cfg
    };
    assert!(deduplicate_entries(&items, &reject_cfg).is_err());

    let mut m1 = match TimelineEntry::marker(10, "Drop", 5_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    m1.tags.insert("bass".to_string());
    let mut m2 = match TimelineEntry::marker(11, "Drop", 5_015) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    m2.tags.insert("fx".to_string());
    m2.notes = "叠加低频".to_string();
    let merge_cfg = DeduplicateConfig {
        policy: DeduplicatePolicy::MergeByTime,
        scope: DeduplicateScope::ByPosition,
        case_sensitive: false,
        tolerance_ms: 20,
    };
    let merge_rep = match deduplicate_entries(&[m1, m2], &merge_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(merge_rep.entries.len(), 1);
    assert_eq!(merge_rep.merged_count, 1);
    assert!(merge_rep.entries[0].tags.contains("bass"));
    assert!(merge_rep.entries[0].tags.contains("fx"));
    assert!(merge_rep.entries[0].notes.contains("叠加低频"));
}

#[test]
fn csv_bidirectional_round_trip_with_escaping() {
    let mut m = match TimelineEntry::marker(1, "Intro, \"Soft\"", 0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    m.color_hex = Some("#11AAFF".to_string());
    m.notes = "前奏, 淡入".to_string();
    m.tags.insert("intro".to_string());
    m.tags.insert("soft".to_string());
    m.performer = Some("Alice".to_string());

    let mut r = match TimelineEntry::region(2, "Chorus", 32_500, 64_125) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    r.color_hex = Some("#FF5500".to_string());
    r.notes = "副歌段落".to_string();

    let cfg = CsvConfig::default();
    let exported = match export_csv(&[r.clone(), m.clone()], &cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let imported = match import_csv(&exported, &cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };

    assert_eq!(imported.entries.len(), 2);
    assert_eq!(imported.entries[0].name, "Intro, \"Soft\"");
    assert_eq!(imported.entries[0].color_hex.as_deref(), Some("#11AAFF"));
    assert_eq!(imported.entries[0].performer.as_deref(), Some("Alice"));
    assert_eq!(imported.entries[1].kind, EntryKind::Region);
    assert_eq!(imported.entries[1].duration_ms(), 31_625);

    let report = verify_round_trip(&[m, r], &imported.entries);
    assert!(report.entry_count_match);
    assert!(report.names_match);
    assert!(report.kinds_match);
    assert_eq!(report.max_start_delta_ms, 0);
    assert_eq!(report.max_end_delta_ms, 0);
}

#[test]
fn cue_bidirectional_round_trip_and_csv_cross_convert() {
    let mut m1 = match TimelineEntry::marker(1, "Opening", 0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    m1.performer = Some("Band".to_string());
    let mut r1 = match TimelineEntry::region(2, "Solo", 90_000, 125_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    r1.color_hex = Some("#00CC88".to_string());
    r1.tags.insert("guitar".to_string());
    r1.notes = "吉他独奏".to_string();

    let cue_cfg = CueConfig {
        sheet_meta: CueSheetMeta {
            title: Some("Demo Album".to_string()),
            performer: Some("Band".to_string()),
            file_name: Some("mix.wav".to_string()),
            file_type: "WAVE".to_string(),
        },
        deduplicate: None,
        max_tracks: 99,
        strict_commands: true,
    };

    let cue_text = match export_cue(&[m1.clone(), r1.clone()], &cue_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(cue_text.contains("TITLE \"Demo Album\""));
    assert!(cue_text.contains("TRACK 02 AUDIO"));
    assert!(cue_text.contains("INDEX 01 01:30:00"));

    let cue_back = match import_cue(&cue_text, &cue_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(cue_back.sheet_meta.title.as_deref(), Some("Demo Album"));
    assert_eq!(cue_back.entries.len(), 2);
    let rt = verify_round_trip(&[m1, r1], &cue_back.entries);
    assert!(rt.entry_count_match);
    assert!(rt.names_match);
    assert!(rt.kinds_match);
    assert!(rt.max_start_delta_ms <= 7);

    let csv_cfg = CsvConfig::default();
    let csv_out = match convert_cue_to_csv(&cue_text, &cue_cfg, &csv_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let cue_again = match convert_csv_to_cue(&csv_out, &csv_cfg, &cue_cfg) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(cue_again.contains("Solo"));
}

#[test]
fn csv_error_messages_are_chinese() {
    let cfg = CsvConfig::default();
    let err = match import_csv("bad_col1,bad_col2\n1,2\n", &cfg) {
        Ok(_) => return assert!(false, "应当返回表头错误"),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("CSV"));
    assert!(msg.contains("表头"));

    let bad_row = match import_csv("id,kind,name,start,end\n1,marker,Test,not_a_tc,\n", &cfg) {
        Ok(_) => return assert!(false, "应当返回行解析错误"),
        Err(e) => e,
    };
    assert!(bad_row.to_string().contains("解析失败"));
}
