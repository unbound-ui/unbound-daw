use super::*;
use std::collections::BTreeMap;

fn map_err_str<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

fn make_marker(
    id: u32,
    name: &str,
    position_samples: u64,
    kind: MarkerKind,
    color: Option<RgbaColor>,
    comment: &str,
    track_name: Option<&str>,
) -> ProjectMarker {
    ProjectMarker {
        id,
        name: name.to_string(),
        position_samples,
        kind,
        color,
        comment: comment.to_string(),
        track_name: track_name.map(str::to_string),
        metadata: BTreeMap::new(),
    }
}

fn make_region(
    id: u32,
    name: &str,
    start_samples: u64,
    end_samples: u64,
    color: Option<RgbaColor>,
    comment: &str,
    track_name: Option<&str>,
) -> ProjectRegion {
    ProjectRegion {
        id,
        name: name.to_string(),
        start_samples,
        end_samples,
        color,
        comment: comment.to_string(),
        track_name: track_name.map(str::to_string),
        metadata: BTreeMap::new(),
    }
}

#[test]
fn test_timecode_rates_metadata_and_24h_bounds() -> Result<(), String> {
    let rates = [
        TimecodeRate::Fps23976,
        TimecodeRate::Fps24,
        TimecodeRate::Fps25,
        TimecodeRate::Fps2997Ndf,
        TimecodeRate::Fps2997Df,
        TimecodeRate::Fps30,
        TimecodeRate::Fps50,
        TimecodeRate::Fps5994Ndf,
        TimecodeRate::Fps5994Df,
        TimecodeRate::Fps60,
    ];
    for rate in rates {
        let (num, den) = rate.rational_fps();
        assert!(num > 0 && den > 0);
        assert!(rate.nominal_fps() >= 24);
        assert!(!rate.label().is_empty());
        let max_frames = rate.frames_per_24_hours();
        let last = SmpteTimecode::from_frame_index(max_frames - 1, rate).map_err(map_err_str)?;
        assert_eq!(last.hours, 23);
        assert_eq!(last.minutes, 59);
        assert_eq!(last.seconds, 59);
        assert_eq!(last.frames, rate.nominal_fps() - 1);
        assert_eq!(
            last.to_frame_index(rate).map_err(map_err_str)?,
            max_frames - 1
        );
        let err = SmpteTimecode::from_frame_index(max_frames, rate);
        assert!(matches!(err, Err(CodecError::FrameIndexOutOfRange { .. })));
    }
    assert_eq!(TimecodeRate::Fps2997Df.frames_per_24_hours(), 2_589_408);
    assert_eq!(TimecodeRate::Fps5994Df.frames_per_24_hours(), 5_178_816);
    Ok(())
}

#[test]
fn test_drop_frame_2997_and_5994_exact_boundaries() -> Result<(), String> {
    let rate29 = TimecodeRate::Fps2997Df;
    let tc_before = SmpteTimecode::new(0, 0, 59, 29, rate29).map_err(map_err_str)?;
    let idx_before = tc_before.to_frame_index(rate29).map_err(map_err_str)?;
    assert_eq!(idx_before, 1799);
    let tc_after = SmpteTimecode::from_frame_index(1800, rate29).map_err(map_err_str)?;
    assert_eq!(tc_after.format_canonical(), "00:01:00;02");
    assert_eq!(tc_after.to_string(), "00:01:00;02");
    assert_eq!(tc_after.to_frame_index(rate29).map_err(map_err_str)?, 1800);

    let tc_959 = SmpteTimecode::new(0, 9, 59, 29, rate29).map_err(map_err_str)?;
    let idx_959 = tc_959.to_frame_index(rate29).map_err(map_err_str)?;
    let tc_1000 = SmpteTimecode::from_frame_index(idx_959 + 1, rate29).map_err(map_err_str)?;
    assert_eq!(tc_1000.format_canonical(), "00:10:00;00");
    assert_eq!(
        tc_1000.to_frame_index(rate29).map_err(map_err_str)?,
        idx_959 + 1
    );

    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 0, rate29),
        Err(CodecError::IllegalDropFrameNumber { .. })
    ));
    assert!(matches!(
        SmpteTimecode::new(0, 1, 0, 1, rate29),
        Err(CodecError::IllegalDropFrameNumber { .. })
    ));

    let rate59 = TimecodeRate::Fps5994Df;
    let tc59_before = SmpteTimecode::new(0, 0, 59, 59, rate59).map_err(map_err_str)?;
    let idx59 = tc59_before.to_frame_index(rate59).map_err(map_err_str)?;
    let tc59_after = SmpteTimecode::from_frame_index(idx59 + 1, rate59).map_err(map_err_str)?;
    assert_eq!(tc59_after.format_canonical(), "00:01:00;04");
    assert!(matches!(
        SmpteTimecode::new(0, 2, 0, 3, rate59),
        Err(CodecError::IllegalDropFrameNumber { .. })
    ));

    for idx in [0_u64, 1798, 1799, 1800, 1801, 17981, 17982, 107892, 500000] {
        let tc = SmpteTimecode::from_frame_index(idx, rate29).map_err(map_err_str)?;
        assert_eq!(tc.to_frame_index(rate29).map_err(map_err_str)?, idx);
    }
    Ok(())
}

#[test]
fn test_timecode_parsing_samples_and_timebase_offset() -> Result<(), String> {
    let parsed_strict =
        SmpteTimecode::parse("01:02:03;04", TimecodeRate::Fps2997Df, true).map_err(map_err_str)?;
    assert!(parsed_strict.drop_frame);
    assert!(matches!(
        SmpteTimecode::parse("01:02:03:04", TimecodeRate::Fps2997Df, true),
        Err(CodecError::DropFrameFlagMismatch { .. })
    ));
    let parsed_lenient =
        SmpteTimecode::parse("01:02:03.04", TimecodeRate::Fps2997Df, false).map_err(map_err_str)?;
    assert_eq!(parsed_lenient, parsed_strict);

    assert!(matches!(
        SmpteTimecode::parse("01:02:03.04", TimecodeRate::Fps2997Df, true),
        Err(CodecError::InvalidTimecodeFormat { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse("25:00:00:00", TimecodeRate::Fps25, true),
        Err(CodecError::TimecodeComponentOutOfRange { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse("00:60:00:00", TimecodeRate::Fps25, true),
        Err(CodecError::TimecodeComponentOutOfRange { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse("00:00:60:00", TimecodeRate::Fps25, true),
        Err(CodecError::TimecodeComponentOutOfRange { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse("00:00:00:25", TimecodeRate::Fps25, true),
        Err(CodecError::TimecodeComponentOutOfRange { .. })
    ));

    let tc_one_sec = SmpteTimecode::new(0, 0, 1, 0, TimecodeRate::Fps25).map_err(map_err_str)?;
    let samples = tc_one_sec
        .to_samples(TimecodeRate::Fps25, 48_000)
        .map_err(map_err_str)?;
    assert_eq!(samples, 48_000);
    let back =
        SmpteTimecode::from_samples(samples, TimecodeRate::Fps25, 48_000).map_err(map_err_str)?;
    assert_eq!(back, tc_one_sec);

    assert!(matches!(
        tc_one_sec.to_samples(TimecodeRate::Fps25, 0),
        Err(CodecError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        SmpteTimecode::from_samples(0, TimecodeRate::Fps25, 0),
        Err(CodecError::InvalidSampleRate { .. })
    ));

    let one_hour_frames = SmpteTimecode::new(1, 0, 0, 0, TimecodeRate::Fps25)
        .map_err(map_err_str)?
        .to_frame_index(TimecodeRate::Fps25)
        .map_err(map_err_str)?;
    let tb =
        TimelineTimebase::new(48_000, TimecodeRate::Fps25, one_hour_frames).map_err(map_err_str)?;
    let tc_zero = tb.samples_to_timecode(0).map_err(map_err_str)?;
    assert_eq!(tc_zero.format_canonical(), "01:00:00:00");
    assert_eq!(tb.timecode_to_samples(tc_zero).map_err(map_err_str)?, 0);

    let micros = samples_to_seconds_micros(72_000, 48_000).map_err(map_err_str)?;
    assert_eq!(micros, 1_500_000);
    assert_eq!(
        seconds_micros_to_samples(micros, 48_000).map_err(map_err_str)?,
        72_000
    );
    Ok(())
}

#[test]
fn test_color_and_marker_kind_roundtrip() -> Result<(), String> {
    let rgb = RgbaColor::parse_hex("#268BD2").map_err(map_err_str)?;
    assert_eq!(rgb.to_hex(), "#268BD2");
    assert_eq!(rgb.to_edl_color_name(), "BLUE");
    assert_eq!(RgbaColor::from_edl_color_name("blue"), Some(rgb));

    let rgba = RgbaColor::parse_hex("#DC322F80").map_err(map_err_str)?;
    assert_eq!(rgba.to_hex(), "#DC322F80");
    assert_eq!(rgba.to_edl_color_name(), "RED");

    assert!(matches!(
        RgbaColor::parse_hex("#XYZ"),
        Err(CodecError::InvalidHexColor { .. })
    ));

    let kinds = [
        ("CUE", MarkerKind::Cue),
        ("CHAPTER", MarkerKind::Chapter),
        ("SECTION", MarkerKind::Section),
        ("PUNCH_IN", MarkerKind::PunchIn),
        ("PUNCH_OUT", MarkerKind::PunchOut),
        ("SYNC_POINT", MarkerKind::SyncPoint),
        ("COMMENT", MarkerKind::Comment),
        ("AD_BREAK", MarkerKind::Custom(String::from("AD_BREAK"))),
    ];
    for (code, target) in kinds {
        let parsed = MarkerKind::parse(code);
        assert_eq!(parsed, target);
        assert_eq!(parsed.as_code(), code);
    }
    Ok(())
}

#[test]
fn test_validation_overlaps_and_merge_strategies() -> Result<(), String> {
    let tb = TimelineTimebase::new(48_000, TimecodeRate::Fps25, 0).map_err(map_err_str)?;
    let mut set = TimelineAnnotationSet::new("测试工程", tb);
    set.markers.push(make_marker(
        1,
        "前奏",
        96_000,
        MarkerKind::Section,
        None,
        "",
        None,
    ));
    set.markers
        .push(make_marker(1, "", 48_000, MarkerKind::Cue, None, "", None));
    set.regions
        .push(make_region(1, "主歌 A", 0, 96_000, None, "", None));
    set.regions
        .push(make_region(2, "副歌叠入", 48_000, 144_000, None, "", None));

    let mut policy = ValidationPolicy::default();
    policy.require_monotonic_order = true;
    let report = set.validate(&policy);
    assert!(!report.is_valid());
    assert!(report.error_count >= 3);
    assert!(report.warning_count >= 1);
    for diag in &report.diagnostics {
        let text = diag.to_string();
        assert!(!text.is_empty());
    }

    policy.allow_region_overlap = true;
    let report_warn = set.validate(&policy);
    assert!(
        report_warn
            .diagnostics
            .iter()
            .any(|d| d.code == "REGION_OVERLAP" && d.severity == DiagnosticSeverity::Warning)
    );

    let mut base = TimelineAnnotationSet::new("基础", tb);
    base.markers.push(make_marker(
        1,
        "原始标记",
        48_000,
        MarkerKind::Cue,
        None,
        "",
        None,
    ));
    base.regions
        .push(make_region(1, "原始区间", 0, 48_000, None, "", None));

    let mut incoming = TimelineAnnotationSet::new("导入", tb);
    incoming.markers.push(make_marker(
        1,
        "新标记",
        96_000,
        MarkerKind::Chapter,
        None,
        "",
        None,
    ));
    incoming
        .regions
        .push(make_region(1, "新区间", 96_000, 144_000, None, "", None));

    let mut kept = base.clone();
    kept.merge_from(&incoming, ConflictStrategy::KeepExisting);
    assert_eq!(kept.markers.len(), 1);
    assert_eq!(kept.markers[0].name, "原始标记");

    let mut overwritten = base.clone();
    overwritten.merge_from(&incoming, ConflictStrategy::OverwriteIncoming);
    assert_eq!(overwritten.markers.len(), 1);
    assert_eq!(overwritten.markers[0].name, "新标记");

    let mut renumbered = base.clone();
    renumbered.merge_from(&incoming, ConflictStrategy::RenumberIncoming);
    assert_eq!(renumbered.markers.len(), 2);
    assert_eq!(renumbered.regions.len(), 2);
    assert_eq!(renumbered.markers[1].id, 2);
    assert_eq!(renumbered.regions[1].id, 2);
    Ok(())
}

#[test]
fn test_csv_codec_dialects_quoting_bom_and_formula_sanitization() -> Result<(), String> {
    let tb = TimelineTimebase::new(48_000, TimecodeRate::Fps25, 0).map_err(map_err_str)?;
    let mut set = TimelineAnnotationSet::new("母带工程", tb);
    set.markers.push(make_marker(
        1,
        "=前奏, \"重点\"\n多行标记",
        48_000,
        MarkerKind::Chapter,
        Some(RgbaColor::from_rgb(38, 139, 210)),
        "带逗号,与引号\"的备注",
        Some("主轨"),
    ));
    set.regions.push(make_region(
        1,
        "第一乐章",
        96_000,
        240_000,
        Some(RgbaColor::from_rgb(220, 50, 47)),
        "时长三秒",
        Some("弦乐"),
    ));

    let configs = [
        CsvCodecConfig {
            dialect: CsvDialect::CanonicalUnbound,
            time_format: CsvTimeFormat::Timecode,
            emit_utf8_bom: true,
            use_crlf: true,
            strict_timecode_separator: true,
            sanitize_formula_cells: true,
            length_tolerance_samples: 2,
        },
        CsvCodecConfig {
            dialect: CsvDialect::ReaperCompatible,
            time_format: CsvTimeFormat::Samples,
            emit_utf8_bom: false,
            use_crlf: false,
            strict_timecode_separator: true,
            sanitize_formula_cells: false,
            length_tolerance_samples: 0,
        },
        CsvCodecConfig {
            dialect: CsvDialect::ProToolsTabDelimited,
            time_format: CsvTimeFormat::Seconds,
            emit_utf8_bom: false,
            use_crlf: false,
            strict_timecode_separator: true,
            sanitize_formula_cells: false,
            length_tolerance_samples: 2,
        },
    ];

    for cfg in &configs {
        let encoded = CsvCodec::encode(&set, cfg).map_err(map_err_str)?;
        if cfg.emit_utf8_bom {
            assert!(encoded.starts_with('\u{FEFF}'));
        }
        if cfg.sanitize_formula_cells {
            assert!(encoded.contains("'=前奏"));
        }
        let decoded = CsvCodec::decode(&encoded, "母带工程", tb, cfg).map_err(map_err_str)?;
        assert_eq!(decoded.markers.len(), 1);
        assert_eq!(decoded.regions.len(), 1);
        assert_eq!(decoded.markers[0].name, set.markers[0].name);
        assert_eq!(decoded.markers[0].position_samples, 48_000);
        assert_eq!(decoded.regions[0].start_samples, 96_000);
        assert_eq!(decoded.regions[0].end_samples, 240_000);
    }

    let auto_cfg = CsvCodecConfig {
        time_format: CsvTimeFormat::AutoDetect,
        ..CsvCodecConfig::default()
    };
    let chinese_csv = "编号,名称,开始,结束,长度,备注\nM1,开场,00:00:01:00,,,自动识别时间码\nR1,段落,2.000000,,1.500000,按长度推导结束\n";
    let parsed_cn =
        CsvCodec::decode(chinese_csv, "中文表头", tb, &auto_cfg).map_err(map_err_str)?;
    assert_eq!(parsed_cn.markers.len(), 1);
    assert_eq!(parsed_cn.regions.len(), 1);
    assert_eq!(parsed_cn.regions[0].start_samples, 96_000);
    assert_eq!(parsed_cn.regions[0].end_samples, 168_000);

    let bad_quote = "#,Name,Start\nM1,\"未闭合,00:00:01:00\n";
    assert!(matches!(
        CsvCodec::decode(bad_quote, "错引号", tb, &CsvCodecConfig::default()),
        Err(CodecError::CsvUnterminatedQuote { line: 2 })
    ));

    let bad_len = "#,Name,Start,End,Length\nR1,冲突区间,00:00:01:00,00:00:03:00,00:00:05:00\n";
    assert!(matches!(
        CsvCodec::decode(bad_len, "长度冲突", tb, &CsvCodecConfig::default()),
        Err(CodecError::CsvLengthMismatch { line: 2, .. })
    ));

    let missing_hdr = "Foo,Bar\n1,2\n";
    assert!(matches!(
        CsvCodec::decode(missing_hdr, "缺表头", tb, &CsvCodecConfig::default()),
        Err(CodecError::CsvMissingRequiredHeader { .. })
    ));
    Ok(())
}

#[test]
fn test_edl_codec_cmx3600_roundtrip_and_errors() -> Result<(), String> {
    let rate = TimecodeRate::Fps2997Df;
    let tb = TimelineTimebase::new(48_000, rate, 0).map_err(map_err_str)?;
    let edl_cfg = EdlCodecConfig::default();

    let sample_edl = "\
TITLE: 纪录片混音母版
FCM: DROP FRAME

001  AX       AA/V  C        00:00:00;00 00:00:10;00 00:00:00;00 00:00:10;00
* FROM CLIP NAME: 开场旁白
* COMMENT: 需降噪处理
* TRACK: 对白主轨
* COLOR: #DC322F
* LOC: 00:00:05;00 RED 呼吸声修剪 | 切点检查

002  REEL02   AA    D    015 00:01:00;02 00:01:10;02 00:00:10;00 00:00:20;00
* FROM CLIP NAME: 配乐淡入
M2   REEL02   029.97          00:01:00;02

003  REEL03   V     W001 012 00:02:00;02 00:02:05;02 00:00:20;00 00:00:25;00
* FROM CLIP NAME: 转场镜头
";

    let doc = EdlCodec::decode_document(sample_edl, rate, &edl_cfg).map_err(map_err_str)?;
    assert_eq!(doc.title, "纪录片混音母版");
    assert_eq!(doc.events.len(), 3);
    assert_eq!(doc.events[0].locators.len(), 1);
    assert!(matches!(
        doc.events[1].transition,
        EdlTransition::Dissolve {
            duration_frames: 15
        }
    ));
    assert!(matches!(
        doc.events[2].transition,
        EdlTransition::Wipe {
            code: 1,
            duration_frames: 12
        }
    ));

    let re_encoded = EdlCodec::encode_document(&doc, &edl_cfg).map_err(map_err_str)?;
    let doc2 = EdlCodec::decode_document(&re_encoded, rate, &edl_cfg).map_err(map_err_str)?;
    assert_eq!(doc2.events.len(), 3);
    assert_eq!(doc2.events[0].clip_name, doc.events[0].clip_name);

    let set = EdlCodec::to_annotation_set(&doc, tb).map_err(map_err_str)?;
    assert_eq!(set.regions.len(), 3);
    assert_eq!(set.markers.len(), 1);
    assert_eq!(set.markers[0].name, "呼吸声修剪");
    assert_eq!(set.markers[0].comment, "切点检查");
    assert_eq!(set.regions[0].track_name.as_deref(), Some("对白主轨"));

    let bad_fcm = "TITLE: 错误\nFCM: NON-DROP FRAME\n";
    assert!(matches!(
        EdlCodec::decode_document(bad_fcm, TimecodeRate::Fps2997Df, &edl_cfg),
        Err(CodecError::EdlFcmMismatch { .. })
    ));

    let bad_dur = "TITLE: 时长不匹配\nFCM: NON-DROP FRAME\n001 AX A C 00:00:00:00 00:00:05:00 00:00:00:00 00:00:08:00\n";
    assert!(matches!(
        EdlCodec::decode_document(bad_dur, TimecodeRate::Fps25, &edl_cfg),
        Err(CodecError::EdlEventDurationError {
            event_number: 1,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_cross_format_csv_edl_pipeline_and_chinese_errors() -> Result<(), String> {
    let tb = TimelineTimebase::new(48_000, TimecodeRate::Fps25, 0).map_err(map_err_str)?;
    let csv_cfg = CsvCodecConfig::default();
    let edl_cfg = EdlCodecConfig::default();
    let policy = ValidationPolicy::default();

    let source_csv = "\
#,Name,Kind,Start,End,Length,Color,Track,Comment
M1,定音点,SYNC_POINT,00:00:02:00,,,#268BD2,母线,对齐视频首帧
M2,独立尾标,CUE,00:00:12:00,,,#859900,母线,片尾淡出
R1,场景一,REGION,00:00:00:00,00:00:05:00,00:00:05:00,#DC322F,对白,第一段
R2,场景二,REGION,00:00:05:00,00:00:10:00,00:00:05:00,#B58900,音乐,第二段
";

    let to_edl = convert_between_formats(
        source_csv,
        InteropFormat::Csv,
        InteropFormat::Edl,
        "跨格式互操作",
        tb,
        &csv_cfg,
        &edl_cfg,
        &policy,
    )
    .map_err(map_err_str)?;
    assert_eq!(to_edl.marker_count, 2);
    assert_eq!(to_edl.region_count, 2);
    assert!(to_edl.report.is_valid());
    assert!(to_edl.output_text.contains("TITLE: 跨格式互操作"));
    assert!(to_edl.output_text.contains("* LOC:"));

    let back_csv = convert_between_formats(
        &to_edl.output_text,
        InteropFormat::Edl,
        InteropFormat::Csv,
        "跨格式互操作",
        tb,
        &csv_cfg,
        &edl_cfg,
        &policy,
    )
    .map_err(map_err_str)?;
    assert_eq!(back_csv.marker_count, 2);
    assert_eq!(back_csv.region_count, 2);
    assert!(back_csv.output_text.contains("场景一"));
    assert!(back_csv.output_text.contains("场景二"));

    let overlap_csv = "\
#,Name,Kind,Start,End,Length,Color,Track,Comment
R1,重叠一,REGION,00:00:00:00,00:00:05:00,00:00:05:00,,,
R2,重叠二,REGION,00:00:03:00,00:00:08:00,00:00:05:00,,,
";
    let err = convert_between_formats(
        overlap_csv,
        InteropFormat::Csv,
        InteropFormat::Edl,
        "重叠拦截",
        tb,
        &csv_cfg,
        &edl_cfg,
        &policy,
    );
    assert!(matches!(err, Err(CodecError::ValidationFailed { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("校验未通过"));
    }

    let sample_errors = [
        CodecError::InvalidSampleRate { sample_rate_hz: 0 },
        CodecError::InvalidTimecodeFormat {
            raw: String::from("bad"),
        },
        CodecError::TimecodeComponentOutOfRange {
            field: "帧",
            value: 99,
            max_allowed: 29,
        },
        CodecError::DropFrameFlagMismatch {
            rate_label: "29.97 DF",
            actual_drop_frame: false,
        },
        CodecError::IllegalDropFrameNumber {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0,
            rate_label: "29.97 DF",
        },
        CodecError::FrameIndexOutOfRange {
            frame_index: 9_999_999,
            max_frames: 2_589_408,
        },
        CodecError::InvalidHexColor {
            raw: String::from("#123"),
        },
        CodecError::InvalidRegionBounds {
            region_id: 1,
            start_samples: 10,
            end_samples: 5,
        },
        CodecError::CsvUnterminatedQuote { line: 3 },
        CodecError::CsvStrayQuote { line: 4, column: 2 },
        CodecError::CsvMissingRequiredHeader {
            column_name: "Start",
        },
        CodecError::CsvRowParseError {
            line: 5,
            detail: String::from("字段错误"),
        },
        CodecError::CsvLengthMismatch {
            line: 6,
            computed_samples: 100,
            declared_samples: 200,
            tolerance_samples: 2,
        },
        CodecError::EdlSyntaxError {
            line: 7,
            detail: String::from("语法错误"),
        },
        CodecError::EdlFcmMismatch {
            declared_drop_frame: true,
            rate_label: "25 NDF",
        },
        CodecError::EdlEventDurationError {
            event_number: 1,
            detail: String::from("时长不一致"),
        },
        CodecError::ValidationFailed {
            error_count: 1,
            summary: String::from("存在冲突"),
        },
        CodecError::Overflow {
            context: "测试溢出",
        },
    ];
    for e in sample_errors {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    Ok(())
}
