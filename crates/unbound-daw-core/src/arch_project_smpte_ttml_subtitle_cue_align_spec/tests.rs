use super::*;

fn default_region(id: &str) -> TtmlRegion {
    TtmlRegion {
        id: id.to_owned(),
        origin_x_pct_x10: 100,
        origin_y_pct_x10: 750,
        extent_w_pct_x10: 800,
        extent_h_pct_x10: 150,
        display_align: DisplayAlign::After,
    }
}

fn make_cue(id: &str, begin: &str, end: &str, region_id: &str, text: &str) -> RawTtmlCue {
    RawTtmlCue {
        id: id.to_owned(),
        begin_raw: begin.to_owned(),
        end_raw: end.to_owned(),
        region_id: region_id.to_owned(),
        text: text.to_owned(),
        speaker_tag: None,
    }
}

#[test]
fn ndf_timecode_round_trip() {
    let rates = [
        SmpteFrameRate::fps_24(),
        SmpteFrameRate::fps_25(),
        SmpteFrameRate::fps_30(),
        SmpteFrameRate::fps_60(),
    ];
    for rate in rates {
        let samples = [0u64, 1, rate.nominal_fps() as u64, 3_600, 108_000];
        for idx in samples {
            let tc = SmpteTimecode::from_frame_index(idx, rate);
            assert!(tc.is_ok());
            if let Ok(parsed) = tc {
                let formatted = parsed.format_smpte();
                let reparsed = SmpteTimecode::parse_smpte(&formatted, "c1", rate);
                assert!(reparsed.is_ok());
                if let Ok(tc2) = reparsed {
                    assert_eq!(tc2.to_frame_index(rate), Ok(idx));
                }
            }
        }
    }
}

#[test]
fn drop_frame_29_97_skips_invalid_frames_and_round_trips() {
    let rate = SmpteFrameRate::fps_29_97_df();
    assert_eq!(
        SmpteTimecode::parse_smpte("00:01:00;00", "c1", rate),
        Err(TtmlSubtitleSpecError::InvalidDropFrameTimecode {
            cue_id: "c1".to_owned(),
            raw: "00:01:00;00".to_owned(),
        })
    );
    assert_eq!(
        SmpteTimecode::parse_smpte("00:01:00;01", "c1", rate),
        Err(TtmlSubtitleSpecError::InvalidDropFrameTimecode {
            cue_id: "c1".to_owned(),
            raw: "00:01:00;01".to_owned(),
        })
    );
    assert!(SmpteTimecode::parse_smpte("00:01:00;02", "c1", rate).is_ok());
    assert!(SmpteTimecode::parse_smpte("00:10:00;00", "c1", rate).is_ok());

    let indices = [
        0u64, 1_799, 1_800, 1_801, 17_981, 17_982, 17_983, 19_781, 107_892,
    ];
    for idx in indices {
        let tc = SmpteTimecode::from_frame_index(idx, rate);
        assert!(tc.is_ok());
        if let Ok(parsed) = tc {
            assert_eq!(parsed.to_frame_index(rate), Ok(idx));
            let s = parsed.format_smpte();
            assert!(s.contains(';'));
            let reparsed = SmpteTimecode::parse_smpte(&s, "c1", rate);
            assert_eq!(reparsed, Ok(parsed));
        }
    }
}

#[test]
fn drop_frame_59_94_round_trip() {
    let rate = SmpteFrameRate::fps_59_94_df();
    assert!(matches!(
        SmpteTimecode::parse_smpte("00:02:00;03", "c2", rate),
        Err(TtmlSubtitleSpecError::InvalidDropFrameTimecode { .. })
    ));
    assert!(SmpteTimecode::parse_smpte("00:02:00;04", "c2", rate).is_ok());
    assert!(SmpteTimecode::parse_smpte("00:10:00;00", "c2", rate).is_ok());

    for idx in [0u64, 3_599, 3_600, 35_964, 35_965, 215_784] {
        let tc = SmpteTimecode::from_frame_index(idx, rate);
        assert!(tc.is_ok());
        if let Ok(parsed) = tc {
            assert_eq!(parsed.to_frame_index(rate), Ok(idx));
        }
    }
}

#[test]
fn reject_invalid_rate_and_timecode_inputs() {
    assert!(matches!(
        SmpteFrameRate {
            numerator: 0,
            denominator: 1,
            drop_frame: false,
        }
        .validate(),
        Err(TtmlSubtitleSpecError::InvalidFrameRate { .. })
    ));
    assert!(matches!(
        SmpteFrameRate {
            numerator: 25,
            denominator: 1,
            drop_frame: true,
        }
        .validate(),
        Err(TtmlSubtitleSpecError::DropFrameUnsupportedRate { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse_smpte("00:00:00;10", "c1", SmpteFrameRate::fps_25()),
        Err(TtmlSubtitleSpecError::InvalidTimecodeFormat { .. })
    ));
    assert!(matches!(
        SmpteTimecode::parse_smpte("00:00:00:25", "c1", SmpteFrameRate::fps_25()),
        Err(TtmlSubtitleSpecError::FrameOutOfRange { .. })
    ));
}

#[test]
fn tick_rounding_modes_work() {
    let rate = SmpteFrameRate::fps_25();
    let tick_rate = 1_000u64;
    let ticks = 59u64;
    let floor_tc =
        SmpteTimecode::from_ticks_rounded(ticks, rate, tick_rate, FrameRoundingMode::Floor);
    let near_tc =
        SmpteTimecode::from_ticks_rounded(ticks, rate, tick_rate, FrameRoundingMode::Nearest);
    let ceil_tc =
        SmpteTimecode::from_ticks_rounded(ticks, rate, tick_rate, FrameRoundingMode::Ceil);
    assert_eq!(floor_tc.and_then(|t| t.to_frame_index(rate)), Ok(1));
    assert_eq!(near_tc.and_then(|t| t.to_frame_index(rate)), Ok(1));
    assert_eq!(ceil_tc.and_then(|t| t.to_frame_index(rate)), Ok(2));

    let ticks_high = 65u64;
    let near_high =
        SmpteTimecode::from_ticks_rounded(ticks_high, rate, tick_rate, FrameRoundingMode::Nearest);
    assert_eq!(near_high.and_then(|t| t.to_frame_index(rate)), Ok(2));
}

#[test]
fn safe_box_region_validation() {
    let policy = SafeBoxPolicy::broadcast_default();
    assert!(
        default_region("bottom")
            .validate_against_safe_box(&policy)
            .is_ok()
    );

    let bad_margin = TtmlRegion {
        id: "edge".to_owned(),
        origin_x_pct_x10: 50,
        origin_y_pct_x10: 750,
        extent_w_pct_x10: 800,
        extent_h_pct_x10: 150,
        display_align: DisplayAlign::After,
    };
    let err = bad_margin.validate_against_safe_box(&policy);
    assert!(matches!(
        err,
        Err(TtmlSubtitleSpecError::RegionOutOfSafeBox { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("安全框"));
    }
}

#[test]
fn line_count_line_width_and_cps_enforced() {
    let rate = SmpteFrameRate::fps_25();
    let policy = SafeBoxPolicy::broadcast_default();
    let regions = vec![default_region("r1")];

    let too_many_lines = vec![make_cue(
        "c1",
        "00:00:01:00",
        "00:00:04:00",
        "r1",
        "第一行\n第二行\n第三行",
    )];
    assert!(matches!(
        align_and_validate_cues(
            &too_many_lines,
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::TooManyLines {
            actual_lines: 3,
            max_lines: 2,
            ..
        })
    ));

    let narrow_policy = SafeBoxPolicy {
        max_chars_per_line: 4,
        ..SafeBoxPolicy::broadcast_default()
    };
    let too_long = vec![make_cue(
        "c1",
        "00:00:01:00",
        "00:00:04:00",
        "r1",
        "五个中文字",
    )];
    assert!(matches!(
        align_and_validate_cues(
            &too_long,
            &regions,
            rate,
            &narrow_policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::LineTooLong {
            actual_chars: 5,
            max_chars: 4,
            ..
        })
    ));

    let fast_cps = vec![make_cue(
        "c1",
        "00:00:01:00",
        "00:00:02:00",
        "r1",
        "这是一段在一秒内根本读不完的广播字幕内容用于测试阅读速率限制",
    )];
    assert!(matches!(
        align_and_validate_cues(
            &fast_cps,
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::ReadingSpeedExceeded { .. })
    ));
}

#[test]
fn overlap_error_trim_shift_and_lane_split() {
    let rate = SmpteFrameRate::fps_25();
    let policy = SafeBoxPolicy::broadcast_default();
    let regions = vec![default_region("r1")];

    let cues = vec![
        make_cue("c2", "00:00:02:10", "00:00:04:10", "r1", "第二句"),
        make_cue("c1", "00:00:01:00", "00:00:03:00", "r1", "第一句"),
    ];

    assert!(matches!(
        align_and_validate_cues(
            &cues,
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::UnresolvableOverlap { .. })
    ));

    let trimmed = align_and_validate_cues(
        &cues,
        &regions,
        rate,
        &policy,
        OverlapStrategy::TrimPreviousEnd,
    );
    assert!(trimmed.is_ok());
    if let Ok(report) = trimmed {
        assert_eq!(report.total_overlaps_resolved, 1);
        assert_eq!(report.cues[0].id, "c1");
        assert_eq!(report.cues[1].id, "c2");
        assert!(report.cues[0].end_frame + 2 == report.cues[1].begin_frame);
    }

    let shifted = align_and_validate_cues(
        &cues,
        &regions,
        rate,
        &policy,
        OverlapStrategy::ShiftNextBegin,
    );
    assert!(shifted.is_ok());
    if let Ok(report) = shifted {
        assert_eq!(report.total_overlaps_resolved, 1);
        assert_eq!(report.cues[1].begin_frame, report.cues[0].end_frame + 2);
        assert_eq!(report.cues[1].end_frame - report.cues[1].begin_frame, 50);
    }

    let laned = align_and_validate_cues(
        &cues,
        &regions,
        rate,
        &policy,
        OverlapStrategy::SplitToSeparateLane,
    );
    assert!(laned.is_ok());
    if let Ok(report) = laned {
        assert_eq!(report.total_overlaps_resolved, 1);
        assert_eq!(report.cues[0].lane_index, 0);
        assert_eq!(report.cues[1].lane_index, 1);
        assert_eq!(report.lane_count_by_region.get("r1"), Some(&2));
    }
}

#[test]
fn trim_previous_fails_when_remaining_duration_too_short() {
    let rate = SmpteFrameRate::fps_25();
    let policy = SafeBoxPolicy::broadcast_default();
    let regions = vec![default_region("r1")];
    let cues = vec![
        make_cue("c1", "00:00:01:00", "00:00:03:00", "r1", "第一句"),
        make_cue("c2", "00:00:01:05", "00:00:03:10", "r1", "第二句"),
    ];
    assert!(matches!(
        align_and_validate_cues(
            &cues,
            &regions,
            rate,
            &policy,
            OverlapStrategy::TrimPreviousEnd
        ),
        Err(TtmlSubtitleSpecError::UnresolvableOverlap { .. })
    ));
}

#[test]
fn duplicate_id_unknown_region_and_empty_document_rejected() {
    let rate = SmpteFrameRate::fps_25();
    let policy = SafeBoxPolicy::broadcast_default();
    let regions = vec![default_region("r1")];

    assert_eq!(
        align_and_validate_cues(
            &[],
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::EmptyDocument)
    );

    let dup = vec![
        make_cue("c1", "00:00:01:00", "00:00:02:00", "r1", "甲"),
        make_cue("c1", "00:00:03:00", "00:00:04:00", "r1", "乙"),
    ];
    assert!(matches!(
        align_and_validate_cues(
            &dup,
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::DuplicateCueId(_))
    ));

    let unknown_region = vec![make_cue(
        "c1",
        "00:00:01:00",
        "00:00:02:00",
        "missing",
        "甲",
    )];
    assert!(matches!(
        align_and_validate_cues(
            &unknown_region,
            &regions,
            rate,
            &policy,
            OverlapStrategy::ErrorOnOverlap
        ),
        Err(TtmlSubtitleSpecError::UnknownRegionId { .. })
    ));
}

#[test]
fn render_ttml_xml_and_summary() {
    let rate = SmpteFrameRate::fps_29_97_df();
    let policy = SafeBoxPolicy::broadcast_default();
    let regions = vec![default_region("bottom")];
    let cues = vec![RawTtmlCue {
        id: "p1".to_owned(),
        begin_raw: "00:00:01;00".to_owned(),
        end_raw: "00:00:03;15".to_owned(),
        region_id: "bottom".to_owned(),
        text: "  你好 <世界> & 朋友 \r\n 第二行  ".to_owned(),
        speaker_tag: Some("host".to_owned()),
    }];
    let report = align_and_validate_cues(
        &cues,
        &regions,
        rate,
        &policy,
        OverlapStrategy::ErrorOnOverlap,
    );
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.adjustments.len(), 1);
        assert_eq!(
            rep.adjustments[0].kind,
            AdjustmentKind::NormalizedWhitespace
        );
        let summary = summarize_by_region(&rep);
        assert_eq!(summary.get("bottom"), Some(&1));

        let xml = render_ttml_xml(&rep, &regions, "zh-CN");
        assert!(xml.is_ok());
        if let Ok(doc) = xml {
            assert!(doc.contains("ttp:timeBase=\"smpte\""));
            assert!(doc.contains("ttp:dropMode=\"dropNTSC\""));
            assert!(doc.contains("<tt:p xml:id=\"p1\""));
            assert!(doc.contains("&lt;世界&gt; &amp; 朋友<br/>第二行"));
            assert!(doc.contains("ttm:agent=\"host\""));
        }
    }
}
