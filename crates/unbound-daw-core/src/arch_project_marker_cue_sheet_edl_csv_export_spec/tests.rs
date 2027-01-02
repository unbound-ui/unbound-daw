use super::*;

fn sample_grid(rate: SmpteFrameRate) -> MusicalGrid {
    MusicalGrid {
        tempo_bpm_milli: 120_000,
        time_signature: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        ppq: 480,
        frame_rate: rate,
    }
}

fn sample_range_cue(id: &str, seq: u32, start: u64, end: u64, title: &str) -> MarkerCueEntry {
    let mut tags = BTreeSet::new();
    tags.insert("弦乐".to_string());
    tags.insert("开场".to_string());
    MarkerCueEntry {
        cue_id: id.to_string(),
        sequence_no: seq,
        title: title.to_string(),
        kind: MarkerKind::RangeCue,
        usage: CueUsage::BackgroundInstrumental,
        start_frame: start,
        end_frame: end,
        color_hex: "#1E88E5".to_string(),
        track_name: "主配乐轨".to_string(),
        reel_name: "AX01".to_string(),
        composer_note: "渐强进入，注意对白避让".to_string(),
        isrc: "CNZ012700001".to_string(),
        catalog_code: "UBD-001".to_string(),
        rights_shares: vec![
            RightsShare {
                holder_name: "张三".to_string(),
                ipi_number: "00123456789".to_string(),
                pro_name: "MCSC".to_string(),
                role: RightsRole::Composer,
                share_bps: 5_000,
            },
            RightsShare {
                holder_name: "星河音乐出版".to_string(),
                ipi_number: "00987654321".to_string(),
                pro_name: "ASCAP".to_string(),
                role: RightsRole::Publisher,
                share_bps: 5_000,
            },
        ],
        tags,
    }
}

#[test]
fn smpte_non_drop_roundtrip_all_rates() {
    let rates = [
        SmpteFrameRate::Fps23_976,
        SmpteFrameRate::Fps24,
        SmpteFrameRate::Fps25,
        SmpteFrameRate::Fps29_97NonDrop,
        SmpteFrameRate::Fps30,
        SmpteFrameRate::Fps50,
        SmpteFrameRate::Fps60,
    ];
    for rate in rates {
        for &frame in &[0u64, 1, 23, 24, 59, 60, 1800, 108_000] {
            let tc = frames_to_smpte(frame, rate).ok();
            assert!(tc.is_some());
            let tc = match tc {
                Some(v) => v,
                None => continue,
            };
            let text = tc.to_string();
            let parsed = parse_smpte(&text, rate).ok();
            assert_eq!(parsed, Some(tc));
            assert_eq!(smpte_to_frames(tc, rate).ok(), Some(frame));
        }
    }
}

#[test]
fn smpte_drop_frame_boundary_and_invalid_dropped_slot() {
    let rate = SmpteFrameRate::Fps29_97Drop;
    let tc_before = frames_to_smpte(1799, rate).ok();
    assert_eq!(
        tc_before.map(|t| t.to_string()),
        Some("00:00:59;29".to_string())
    );
    let tc_after = frames_to_smpte(1800, rate).ok();
    assert_eq!(
        tc_after.map(|t| t.to_string()),
        Some("00:01:00;02".to_string())
    );
    let ten_min = frames_to_smpte(17_982, rate).ok();
    assert_eq!(
        ten_min.map(|t| t.to_string()),
        Some("00:10:00;00".to_string())
    );
    let invalid = parse_smpte("00:01:00;00", rate);
    assert!(matches!(
        invalid,
        Err(CueExportError::TimecodeOutOfRange(_))
    ));
    let wrong_sep = parse_smpte("00:01:00:02", rate);
    assert!(matches!(
        wrong_sep,
        Err(CueExportError::InvalidTimecodeFormat(_))
    ));
}

#[test]
fn smpte_5994_drop_frame_roundtrip() {
    let rate = SmpteFrameRate::Fps59_94Drop;
    let tc_skip = frames_to_smpte(3600, rate).ok();
    assert_eq!(
        tc_skip.map(|t| t.to_string()),
        Some("00:01:00;04".to_string())
    );
    for &frame in &[0u64, 3599, 3600, 35_964, 107_892] {
        let tc = frames_to_smpte(frame, rate);
        assert!(tc.is_ok());
        if let Ok(v) = tc {
            assert_eq!(smpte_to_frames(v, rate).ok(), Some(frame));
        }
    }
}

#[test]
fn dual_position_bar_beat_tick_conversion() {
    let grid = sample_grid(SmpteFrameRate::Fps24);
    let p0 = resolve_dual_position(0, grid).ok();
    assert_eq!(
        p0.map(|d| d.musical.to_string()),
        Some("1.1.000".to_string())
    );
    let p_bar2 = resolve_dual_position(48, grid).ok();
    assert_eq!(
        p_bar2.map(|d| d.musical.to_string()),
        Some("2.1.000".to_string())
    );
    let back_frame = grid.musical_to_frame(MusicalPosition {
        bar: 2,
        beat: 1,
        tick: 0,
    });
    assert_eq!(back_frame.ok(), Some(48));
    assert!(parse_musical_position("0.1.000").is_err());
}

#[test]
fn csv_rfc4180_escape_and_roundtrip_with_special_chars() {
    let grid = sample_grid(SmpteFrameRate::Fps24);
    let mut entry = sample_range_cue("CUE-01", 1, 0, 240, "序幕, \"风暴\"之夜");
    entry.composer_note = "第一行说明\n第二行, \"引号\"".to_string();
    let point = MarkerCueEntry {
        cue_id: "MK-01".to_string(),
        sequence_no: 2,
        title: "镜头切换点".to_string(),
        kind: MarkerKind::PointMarker,
        usage: CueUsage::SoundEffect,
        start_frame: 120,
        end_frame: 120,
        color_hex: "#FFB300".to_string(),
        track_name: "标记轨".to_string(),
        reel_name: "AX01".to_string(),
        composer_note: "无".to_string(),
        isrc: String::new(),
        catalog_code: String::new(),
        rights_shares: Vec::new(),
        tags: BTreeSet::new(),
    };
    let csv = serialize_cue_sheet_csv(&[entry.clone(), point.clone()], grid);
    assert!(csv.is_ok());
    if let Ok(text) = csv {
        assert!(text.contains("\"序幕, \"\"风暴\"\"之夜\""));
        assert!(text.contains("\"第一行说明\n第二行, \"\"引号\"\"\""));
        let parsed = parse_cue_sheet_csv(&text, grid);
        assert_eq!(parsed.ok(), Some(vec![entry, point]));
    }
}

#[test]
fn csv_parser_rejects_unclosed_quote() {
    let bad = "cue_id,title\r\nCUE-01,\"未闭合标题";
    let res = parse_rfc4180_csv(bad);
    assert!(matches!(res, Err(CueExportError::CsvParseError { .. })));
}

#[test]
fn summary_overlap_and_rights_validation() {
    let grid = sample_grid(SmpteFrameRate::Fps24);
    let c1 = sample_range_cue("CUE-01", 1, 0, 240, "开场配乐");
    let mut c2 = sample_range_cue("CUE-02", 2, 120, 360, "追逐配乐");
    c2.rights_shares[1].share_bps = 4_000;
    let summary = summarize_cue_sheet(&[c1, c2], grid.frame_rate);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.total_entries, 2);
        assert_eq!(s.range_cue_count, 2);
        assert_eq!(s.point_marker_count, 0);
        assert_eq!(s.total_cue_frames, 480);
        assert_eq!(s.merged_coverage_frames, 360);
        assert_eq!(s.overlaps.len(), 1);
        assert_eq!(s.overlaps[0].overlap_start_frame, 120);
        assert_eq!(s.overlaps[0].overlap_end_frame, 240);
        assert_eq!(s.rights_issues.len(), 1);
    }
}

#[test]
fn edl_and_strict_bundle_export() {
    let grid = sample_grid(SmpteFrameRate::Fps29_97Drop);
    let c1 = sample_range_cue("CUE-10", 1, 0, 1800, "片头主题");
    let bundle = export_project_cue_bundle("测试影片第一集", &[c1], grid, true);
    assert!(bundle.is_ok());
    if let Ok(b) = bundle {
        assert!(
            b.edl
                .starts_with("TITLE: 测试影片第一集\r\nFCM: DROP FRAME\r\n")
        );
        assert!(b.edl.contains("001  AX01     AA/V  C"));
        assert!(b.edl.contains("* FROM CLIP NAME: 片头主题"));
        assert!(b.edl.contains("* CUE_META: CUE-10|RANGE|BI|#1E88E5"));
        assert!(b.edl.contains(
            "* RIGHTS: 张三|00123456789|MCSC|C|5000;星河音乐出版|00987654321|ASCAP|P|5000"
        ));
        assert!(b.summary.rights_issues.is_empty());
    }

    let mut invalid_cue = sample_range_cue("CUE-11", 1, 0, 100, "缺比例");
    invalid_cue.rights_shares[0].share_bps = 3_000;
    let strict_err = export_project_cue_bundle("测试影片", &[invalid_cue], grid, true);
    assert!(matches!(
        strict_err,
        Err(CueExportError::RightsValidationFailed(_))
    ));
}

#[test]
fn duplicate_ids_and_invalid_marker_geometry_rejected() {
    let grid = sample_grid(SmpteFrameRate::Fps24);
    let c1 = sample_range_cue("DUP", 1, 0, 100, "甲");
    let c2 = sample_range_cue("DUP", 2, 200, 300, "乙");
    assert!(matches!(
        serialize_cue_sheet_csv(&[c1, c2], grid),
        Err(CueExportError::DuplicateIdentifier(_))
    ));

    let mut bad_point = sample_range_cue("PT", 1, 10, 20, "错误点标记");
    bad_point.kind = MarkerKind::PointMarker;
    assert!(matches!(
        bad_point.validate(),
        Err(CueExportError::InvalidInput(_))
    ));
}
