use super::{
    AnchorPosition, AnchorQueryFilter, AnchorSpan, AnchorSpecError, AnchorSyntaxKind,
    BarsBeatsTicks, FrameRateSpec, NotePriority, ParseDiagnosticSeverity, ParserConfig,
    ProjectNotesAnchorIndex, RippleAnchorAction, RippleEditOp, RipplePlanItem, SeekDirection,
    SmpteTimecode, TaskCheckboxState, TimelineContext, WallClockTimecode, apply_ripple_to_markdown,
    diff_snapshots, parse_markdown_document, parse_span_expression,
};
use std::collections::BTreeSet;

fn check_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|e| format!("预期成功但返回错误：{}", e))
}

#[test]
fn test_smpte_wall_clock_bbt_sample_conversions_and_drop_frame_rules() -> Result<(), String> {
    let wc = check_ok(WallClockTimecode::new(0, 2, 15, 500))?;
    let wc_us = check_ok(wc.to_microseconds())?;
    assert_eq!(wc_us, 135_500_000);
    assert_eq!(wc.format_canonical(), "02:15.500");
    assert_eq!(WallClockTimecode::from_microseconds(wc_us), wc);

    let smpte_25 = check_ok(SmpteTimecode::new(0, 1, 0, 10, false, FrameRateSpec::Fps25))?;
    let frames_25 = check_ok(smpte_25.to_total_frames(FrameRateSpec::Fps25))?;
    assert_eq!(frames_25, 1_510);
    let us_25 = check_ok(smpte_25.to_microseconds(FrameRateSpec::Fps25))?;
    assert_eq!(us_25, 60_400_000);
    let rt_25 = check_ok(SmpteTimecode::from_microseconds(
        us_25,
        FrameRateSpec::Fps25,
    ))?;
    assert_eq!(rt_25, smpte_25);
    assert_eq!(rt_25.format_canonical(), "00:01:00:10");

    let illegal_df = SmpteTimecode::new(0, 1, 0, 0, true, FrameRateSpec::Fps2997Drop);
    assert!(matches!(
        illegal_df,
        Err(AnchorSpecError::IllegalDropFrameBoundary {
            hours: 0,
            minutes: 1,
            seconds: 0,
            frames: 0
        })
    ));

    let legal_df_10m = check_ok(SmpteTimecode::new(
        0,
        10,
        0,
        0,
        true,
        FrameRateSpec::Fps2997Drop,
    ))?;
    let df_frames = check_ok(legal_df_10m.to_total_frames(FrameRateSpec::Fps2997Drop))?;
    assert_eq!(df_frames, 17_982);
    let rt_df = check_ok(SmpteTimecode::from_total_frames(
        df_frames,
        FrameRateSpec::Fps2997Drop,
    ))?;
    assert_eq!(rt_df, legal_df_10m);
    assert_eq!(rt_df.format_canonical(), "00:10:00;00");

    let ctx = TimelineContext::default();
    let bbt = check_ok(BarsBeatsTicks::new(2, 3, 480, &ctx))?;
    let bbt_us = check_ok(bbt.to_microseconds(&ctx))?;
    assert_eq!(bbt_us, 3_250_000);
    let rt_bbt = check_ok(BarsBeatsTicks::from_microseconds(bbt_us, &ctx))?;
    assert_eq!(rt_bbt, bbt);

    let sample_pos = AnchorPosition::Sample(96_000);
    let sample_us = check_ok(sample_pos.resolve_microseconds(&ctx))?;
    assert_eq!(sample_us, 2_000_000);
    let back_sample = check_ok(sample_pos.resolve_sample(&ctx))?;
    assert_eq!(back_sample, 96_000);

    Ok(())
}

#[test]
fn test_markdown_parse_headings_code_exclusion_and_syntax_variants() -> Result<(), String> {
    let ctx = TimelineContext::default();
    let cfg = ParserConfig::default();
    let md = concat!(
        "# 混音审听笔记\n",
        "## 主歌段落\n",
        "- [ ] [00:12.500] 衰减人声齿音 #vocal trk:lead-vox !p1\n",
        "- [x] @00:00:20:00 检查底鼓相位 #drums track:kick-in\n",
        "参考 `[01:59.000]` 与 `@02:30` 在行内代码中应忽略。\n",
        "```text\n",
        "[03:00.000] 代码块内部时间码应完全跳过\n",
        "@04:00.000\n",
        "```\n",
        "### 副歌进点\n",
        "请核对 [副歌人声区间](tc:01:00.000-01:24.500) 以及 @B5.1.0 与 @S48000 #chorus [!]\n"
    );

    let report = check_ok(parse_markdown_document("notes/mix.md", md, 1, &ctx, &cfg))?;
    assert_eq!(report.headings.len(), 3);
    assert_eq!(
        report.headings[2].breadcrumb,
        vec![
            "混音审听笔记".to_string(),
            "主歌段落".to_string(),
            "副歌进点".to_string()
        ]
    );
    assert_eq!(report.anchors.len(), 5);

    assert_eq!(
        report.anchors[0].syntax_kind,
        AnchorSyntaxKind::BracketTimecode
    );
    assert_eq!(report.anchors[0].start_us, 12_500_000);
    assert_eq!(report.anchors[0].checkbox, TaskCheckboxState::Pending);
    assert_eq!(report.anchors[0].priority, NotePriority::High);
    assert!(report.anchors[0].tags.contains("vocal"));
    assert!(report.anchors[0].track_refs.contains("lead-vox"));

    assert_eq!(report.anchors[1].syntax_kind, AnchorSyntaxKind::AtTimecode);
    assert_eq!(report.anchors[1].start_us, 20_000_000);
    assert_eq!(report.anchors[1].checkbox, TaskCheckboxState::Completed);
    assert!(report.anchors[1].track_refs.contains("kick-in"));

    assert_eq!(
        report.anchors[2].syntax_kind,
        AnchorSyntaxKind::MarkdownLinkAnchor
    );
    assert_eq!(report.anchors[2].label, "副歌人声区间");
    assert_eq!(report.anchors[2].start_us, 60_000_000);
    assert_eq!(report.anchors[2].end_us, 84_500_000);
    assert_eq!(report.anchors[2].priority, NotePriority::Critical);
    assert_eq!(
        report.anchors[2].heading_path,
        vec![
            "混音审听笔记".to_string(),
            "主歌段落".to_string(),
            "副歌进点".to_string()
        ]
    );

    assert_eq!(report.anchors[3].start_us, 8_000_000);
    assert_eq!(report.anchors[4].start_us, 1_000_000);
    assert_eq!(report.anchors[4].start_sample, 48_000);

    Ok(())
}

#[test]
fn test_tags_tracks_checkbox_priority_and_filtered_query() -> Result<(), String> {
    let mut index = check_ok(ProjectNotesAnchorIndex::new(
        TimelineContext::default(),
        ParserConfig::default(),
    ))?;

    let doc_a = concat!(
        "# 人声轨道\n",
        "- [ ] [00:30] 人声高频微调 #vocal #eq trk:vox-main !p1\n",
        "- [x] [00:45] 压缩器比率确认 #vocal trk:vox-main\n"
    );
    let doc_b = concat!(
        "# 母带检查\n",
        "- [ ] [00:15] 限制器真峰值告警 #mastering #eq trk:master-bus !p0\n"
    );

    check_ok(index.upsert_document("vocal.md", doc_a, 1))?;
    check_ok(index.upsert_document("master.md", doc_b, 1))?;

    assert_eq!(index.document_count(), 2);
    assert_eq!(index.anchor_count(), 3);

    let pending = index.pending_tasks_by_timeline();
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].document_id, "master.md");
    assert_eq!(pending[1].document_id, "vocal.md");

    let tag_counts = index.list_tags_with_counts();
    assert_eq!(tag_counts.get("vocal"), Some(&2));
    assert_eq!(tag_counts.get("eq"), Some(&2));
    assert_eq!(tag_counts.get("mastering"), Some(&1));

    let track_counts = index.list_tracks_with_counts();
    assert_eq!(track_counts.get("vox-main"), Some(&2));
    assert_eq!(track_counts.get("master-bus"), Some(&1));

    let mut filter = AnchorQueryFilter::default();
    filter.required_tags.insert("eq".to_string());
    filter.checkbox_filter = Some(TaskCheckboxState::Pending);
    filter.min_priority = Some(NotePriority::Critical);
    let critical_eq = check_ok(index.query_filtered(&filter))?;
    assert_eq!(critical_eq.len(), 1);
    assert_eq!(critical_eq[0].document_id, "master.md");

    let mut kw_filter = AnchorQueryFilter::default();
    kw_filter.keyword = Some("高频".to_string());
    let kw_hits = check_ok(index.query_filtered(&kw_filter))?;
    assert_eq!(kw_hits.len(), 1);
    assert_eq!(kw_hits[0].start_us, 30_000_000);

    Ok(())
}

#[test]
fn test_time_range_intersection_and_seek_directions() -> Result<(), String> {
    let mut index = check_ok(ProjectNotesAnchorIndex::new(
        TimelineContext::default(),
        ParserConfig::default(),
    ))?;

    let md = concat!(
        "- [00:10] 前奏起拍\n",
        "- [过渡段落](tc:00:20-00:50) 铺底合成器\n",
        "- [01:00] 副歌进入\n"
    );
    check_ok(index.upsert_document("arrange.md", md, 1))?;

    let hits = check_ok(index.query_by_time_range(30_000_000, 40_000_000))?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].label, "过渡段落");

    let back = index.nearest_anchor(35_000_000, SeekDirection::Backward);
    assert_eq!(back.map(|a| a.start_us), Some(20_000_000));

    let fwd = index.nearest_anchor(35_000_000, SeekDirection::Forward);
    assert_eq!(fwd.map(|a| a.start_us), Some(60_000_000));

    let any_near = index.nearest_anchor(55_000_000, SeekDirection::Any);
    assert_eq!(any_near.map(|a| a.start_us), Some(60_000_000));

    let bad_window = index.query_by_time_range(50_000_000, 10_000_000);
    assert!(matches!(
        bad_window,
        Err(AnchorSpecError::InvalidQueryWindow { .. })
    ));

    Ok(())
}

#[test]
fn test_ripple_insert_and_delete_plan_and_markdown_rewrite() -> Result<(), String> {
    let mut index = check_ok(ProjectNotesAnchorIndex::new(
        TimelineContext::default(),
        ParserConfig::default(),
    ))?;

    let md = concat!(
        "- [00:10] 保持不变\n",
        "- [00:30] 需后移十秒\n",
        "- [副歌](tc:01:00-01:20) 区间也后移\n"
    );
    check_ok(index.upsert_document("session.md", md, 1))?;

    let insert_plans = check_ok(index.plan_ripple_edit(RippleEditOp::InsertTime {
        at_us: 20_000_000,
        delta_us: 10_000_000,
    }))?;
    assert_eq!(insert_plans.len(), 3);
    assert_eq!(insert_plans[0].action, RippleAnchorAction::Unchanged);
    assert_eq!(insert_plans[1].action, RippleAnchorAction::Shifted);
    assert_eq!(insert_plans[1].new_token, "[00:40]");
    assert_eq!(insert_plans[2].action, RippleAnchorAction::Shifted);
    assert_eq!(insert_plans[2].new_token, "[副歌](tc:01:10-01:30)");

    let rewritten = check_ok(apply_ripple_to_markdown(md, &insert_plans))?;
    assert!(rewritten.contains("- [00:10] 保持不变"));
    assert!(rewritten.contains("- [00:40] 需后移十秒"));
    assert!(rewritten.contains("- [副歌](tc:01:10-01:30) 区间也后移"));

    check_ok(index.upsert_document("session.md", &rewritten, 2))?;
    let del_plans = check_ok(index.plan_ripple_edit(RippleEditOp::DeleteTime {
        start_us: 35_000_000,
        end_us: 45_000_000,
    }))?;
    assert_eq!(del_plans[0].action, RippleAnchorAction::Unchanged);
    assert_eq!(
        del_plans[1].action,
        RippleAnchorAction::OrphanedInDeletedRange
    );
    assert_eq!(del_plans[2].action, RippleAnchorAction::Shifted);
    assert_eq!(del_plans[2].new_start_us, 60_000_000);
    assert_eq!(del_plans[2].new_end_us, 80_000_000);

    Ok(())
}

#[test]
fn test_timeline_context_update_recomputes_bbt_and_samples() -> Result<(), String> {
    let mut ctx = TimelineContext::default();
    ctx.bpm_millibpm = 120_000;
    ctx.sample_rate_hz = 48_000;
    let mut index = check_ok(ProjectNotesAnchorIndex::new(ctx, ParserConfig::default()))?;

    let md = "- @B3.1.0 第三小节起拍\n- @S48000 第48000采样\n";
    check_ok(index.upsert_document("tempo.md", md, 1))?;

    let before = check_ok(index.query_by_time_range(0, 10_000_000))?;
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].start_us, 1_000_000);
    assert_eq!(before[1].start_us, 4_000_000);

    let mut new_ctx = ctx;
    new_ctx.bpm_millibpm = 60_000;
    new_ctx.sample_rate_hz = 96_000;
    let count = check_ok(index.update_timeline_context(new_ctx))?;
    assert_eq!(count, 2);

    let after = check_ok(index.query_by_time_range(0, 20_000_000))?;
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].start_us, 500_000);
    assert_eq!(after[1].start_us, 8_000_000);

    Ok(())
}

#[test]
fn test_strict_mode_out_of_bounds_and_dedupe_diagnostics() -> Result<(), String> {
    let mut ctx = TimelineContext::default();
    ctx.project_duration_us = Some(60_000_000);

    let mut cfg = ParserConfig::default();
    cfg.allow_out_of_bounds_warning = true;
    cfg.dedupe_same_line_identical_span = true;

    let md = "- [00:10] 与 @00:10 重复\n- [01:30] 越界提示\n";
    let report = check_ok(parse_markdown_document("diag.md", md, 1, &ctx, &cfg))?;
    assert_eq!(report.anchors.len(), 2);
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(
        report.diagnostics[0].severity,
        ParseDiagnosticSeverity::Info
    );
    assert_eq!(
        report.diagnostics[1].severity,
        ParseDiagnosticSeverity::Warning
    );

    let mut hard_cfg = cfg;
    hard_cfg.allow_out_of_bounds_warning = false;
    let err_oob = parse_markdown_document("diag.md", "- [01:30] 越界\n", 1, &ctx, &hard_cfg);
    assert!(matches!(
        err_oob,
        Err(AnchorSpecError::AnchorOutOfProjectBounds { .. })
    ));

    let mut strict_cfg = ParserConfig::default();
    strict_cfg.strict_syntax = true;
    let err_bad = parse_markdown_document("bad.md", "- [00:99] 非法秒\n", 1, &ctx, &strict_cfg);
    assert!(matches!(
        err_bad,
        Err(AnchorSpecError::InvalidWallClockField { .. })
    ));

    let inverted = parse_span_expression("01:20-01:10", &ctx, 1);
    assert!(matches!(
        inverted,
        Err(AnchorSpecError::InvertedAnchorRange { .. })
    ));

    Ok(())
}

#[test]
fn test_timeline_marker_projection_and_snapshot_integrity_diff() -> Result<(), String> {
    let mut index = check_ok(ProjectNotesAnchorIndex::new(
        TimelineContext::default(),
        ParserConfig::default(),
    ))?;
    check_ok(index.upsert_document(
        "mix.md",
        "- [ ] [主歌进点](tc:00:10-00:25) #vocal trk:vox !p0\n",
        1,
    ))?;

    let markers = check_ok(index.export_timeline_markers(&AnchorQueryFilter::default()))?;
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].position_us, 10_000_000);
    assert_eq!(markers[0].duration_us, 15_000_000);
    assert_eq!(markers[0].color_hint, "red");
    assert!(!markers[0].completed);

    let snap_before = index.snapshot();
    check_ok(snap_before.verify_integrity())?;

    let mut tampered = snap_before.clone();
    tampered.checksum ^= 0x1;
    assert!(matches!(
        tampered.verify_integrity(),
        Err(AnchorSpecError::SnapshotChecksumMismatch { .. })
    ));

    check_ok(index.upsert_document("extra.md", "- [00:40] 尾声淡出\n", 1))?;
    let snap_after = index.snapshot();
    check_ok(snap_after.verify_integrity())?;

    let diff = diff_snapshots(&snap_before, &snap_after);
    assert_eq!(
        diff.added_documents,
        BTreeSet::from(["extra.md".to_string()])
    );
    assert!(diff.removed_documents.is_empty());
    assert_eq!(diff.added_anchor_ids.len(), 1);

    let summary = index.render_summary_zh();
    assert!(summary.contains("文档 2 篇"));
    assert!(summary.contains("锚点 2 条"));
    assert!(summary.contains("校验和 0x"));

    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese_and_non_empty() {
    let samples = vec![
        AnchorSpecError::EmptyDocumentId,
        AnchorSpecError::DocumentNotFound {
            document_id: "missing.md".to_string(),
        },
        AnchorSpecError::DocumentTooLarge {
            document_id: "big.md".to_string(),
            size_bytes: 2048,
            max_bytes: 1024,
        },
        AnchorSpecError::DropFrameRateMismatch {
            frame_rate: FrameRateSpec::Fps25,
        },
        AnchorSpecError::InvertedAnchorRange {
            start_us: 200,
            end_us: 100,
        },
        AnchorSpecError::InvalidQueryWindow {
            start_us: 500,
            end_us: 100,
        },
        AnchorSpecError::ArithmeticOverflow {
            context: "测试溢出",
        },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_document_removal_and_ripple_patch_safety_errors() -> Result<(), String> {
    let mut index = check_ok(ProjectNotesAnchorIndex::new(
        TimelineContext::default(),
        ParserConfig::default(),
    ))?;
    check_ok(index.upsert_document("a.md", "- [ ] [00:12] 测试 #tag1 trk:bass\n", 1))?;
    assert_eq!(index.anchor_count(), 1);
    assert_eq!(index.list_tags_with_counts().len(), 1);
    assert_eq!(index.list_tracks_with_counts().len(), 1);

    let removed = check_ok(index.remove_document("a.md"))?;
    assert_eq!(removed, 1);
    assert_eq!(index.anchor_count(), 0);
    assert!(index.list_tags_with_counts().is_empty());
    assert!(index.list_tracks_with_counts().is_empty());
    assert!(index.pending_tasks_by_timeline().is_empty());

    let oob_plan = RipplePlanItem {
        anchor_id: 1,
        document_id: "a.md".to_string(),
        line_number: 1,
        byte_start: 0,
        byte_end: 999,
        old_token: "[00:12]".to_string(),
        new_token: "[00:22]".to_string(),
        old_start_us: 12_000_000,
        old_end_us: 12_000_000,
        new_start_us: 22_000_000,
        new_end_us: 22_000_000,
        action: RippleAnchorAction::Shifted,
    };
    assert!(matches!(
        apply_ripple_to_markdown("short", &[oob_plan]),
        Err(AnchorSpecError::RipplePatchOutOfBounds { .. })
    ));

    let overlap_a = RipplePlanItem {
        anchor_id: 1,
        document_id: "a.md".to_string(),
        line_number: 1,
        byte_start: 0,
        byte_end: 6,
        old_token: "abcdef".to_string(),
        new_token: "ABCDEF".to_string(),
        old_start_us: 0,
        old_end_us: 0,
        new_start_us: 1,
        new_end_us: 1,
        action: RippleAnchorAction::Shifted,
    };
    let overlap_b = RipplePlanItem {
        anchor_id: 2,
        document_id: "a.md".to_string(),
        line_number: 1,
        byte_start: 4,
        byte_end: 8,
        old_token: "efgh".to_string(),
        new_token: "EFGH".to_string(),
        old_start_us: 0,
        old_end_us: 0,
        new_start_us: 1,
        new_end_us: 1,
        action: RippleAnchorAction::Shifted,
    };
    assert!(matches!(
        apply_ripple_to_markdown("abcdefghij", &[overlap_a, overlap_b]),
        Err(AnchorSpecError::RipplePatchOverlap { .. })
    ));

    let span = check_ok(parse_span_expression(
        "00:05.250",
        &TimelineContext::default(),
        1,
    ))?;
    assert!(!span.is_range());
    assert!(matches!(
        span,
        AnchorSpan::Point(AnchorPosition::WallClock(_))
    ));

    Ok(())
}
